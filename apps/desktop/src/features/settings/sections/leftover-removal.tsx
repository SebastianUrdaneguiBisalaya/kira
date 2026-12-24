import { useCallback, useState } from "react";

import { projects } from "@kira/ipc";
import type { CommandError, LeftoverWorktree } from "@kira/ipc";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@kira/ui/components/alert-dialog";
import { Field, FieldLabel } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";

import { useText } from "../../preferences/store";

const descriptions = {
  clean: "settings.storage.remove.clean",
  unsaved: "session.delete.unsaved.description",
  unknown: "settings.storage.remove.unknown",
} as const;

function RemovalBody({
  worktree,
  onClose,
  onDone,
}: {
  worktree: LeftoverWorktree;
  onClose: () => void;
  onDone: (path: string) => void;
}) {
  const t = useText();
  // It may have changed since it was listed. Unless it is clean, the user must type its name.
  const [state, setState] = useState(worktree.state);
  const [typed, setTyped] = useState("");
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const { name, path } = worktree;
  const clean = state === "clean";

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await projects.removeLeftover(path, clean ? "safe" : "discardChanges");
      onDone(path);
      onClose();
    } catch (error) {
      const code = (error as CommandError | null)?.code;
      if (code === "uncommittedChanges" || code === "unreferencedCommits") {
        setState("unsaved");
      } else {
        console.error(error);
        setFailed(true);
      }
    } finally {
      setBusy(false);
    }
  }, [path, clean, onDone, onClose]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>
          {t(
            state === "unsaved" ? "session.delete.unsaved.title" : "projects.worktree.remove.title",
          )}
        </AlertDialogTitle>
        <AlertDialogDescription>{t(descriptions[state], { name })}</AlertDialogDescription>
      </AlertDialogHeader>
      {!clean && (
        <Field>
          <FieldLabel htmlFor="leftover-typed-name">
            {t("session.delete.type", { name })}
          </FieldLabel>
          <Input
            id="leftover-typed-name"
            required
            autoComplete="off"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </Field>
      )}
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("projects.worktree.remove.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy || (!clean && typed !== name)}
          onClick={(event) => {
            // Keeps the dialog open: it closes itself when the worktree is removed.
            event.preventDefault();
            void remove();
          }}
        >
          {t(clean ? "projects.worktree.remove.confirm" : "session.delete.discard")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** Confirms deleting a leftover worktree; one that may hold work asks the user to type its name. */
export function LeftoverRemoval({
  worktree,
  onClose,
  onDone,
}: {
  worktree: LeftoverWorktree | null;
  onClose: () => void;
  onDone: (path: string) => void;
}) {
  return (
    <AlertDialog open={worktree !== null} onOpenChange={(open) => !open && onClose()}>
      {worktree && (
        <RemovalBody key={worktree.path} worktree={worktree} onClose={onClose} onDone={onDone} />
      )}
    </AlertDialog>
  );
}
