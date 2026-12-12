import { useCallback, useState } from "react";

import { git } from "@kira/ipc";
import type { CommandError, Worktree } from "@kira/ipc";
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

import { useText } from "../preferences/store";

const lastSegment = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .at(-1) ?? path;

/** What identifies the worktree to the user: its branch, or its folder when it has none. */
export const worktreeName = (worktree: Worktree) => worktree.branch ?? lastSegment(worktree.path);

function RemovalBody({
  dir,
  worktree,
  onClose,
  onDone,
}: {
  dir: string;
  worktree: Worktree;
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useText();
  // Set when the worktree holds work that would be lost: the user must then type its name.
  const [unsaved, setUnsaved] = useState(false);
  const [typed, setTyped] = useState("");
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const name = worktreeName(worktree);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await git.removeWorktree(dir, worktree.path, unsaved ? "discardChanges" : "safe");
      onDone();
      onClose();
    } catch (error) {
      const code = (error as CommandError | null)?.code;
      if (code === "uncommittedChanges" || code === "unreferencedCommits") {
        setUnsaved(true);
      } else {
        console.error(error);
        setFailed(true);
      }
    } finally {
      setBusy(false);
    }
  }, [dir, worktree.path, unsaved, onDone, onClose]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>
          {t(unsaved ? "session.delete.unsaved.title" : "projects.worktree.remove.title")}
        </AlertDialogTitle>
        <AlertDialogDescription>
          {unsaved
            ? t("session.delete.unsaved.description", { name })
            : t("projects.worktree.remove.description", { name })}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {unsaved && (
        <Field>
          <FieldLabel htmlFor="worktree-typed-name">
            {t("session.delete.type", { name })}
          </FieldLabel>
          <Input
            id="worktree-typed-name"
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
          disabled={busy || (unsaved && typed !== name)}
          onClick={(event) => {
            // Keeps the dialog open: it closes itself when the worktree is removed.
            event.preventDefault();
            void remove();
          }}
        >
          {t(unsaved ? "session.delete.discard" : "projects.worktree.remove.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/**
 * Confirms removing a worktree. A clean one asks once; one with uncommitted work, or commits no
 * branch holds, asks the user to type its name before anything is discarded.
 */
export function WorktreeRemoval({
  dir,
  worktree,
  onClose,
  onDone,
}: {
  dir: string;
  worktree: Worktree | null;
  onClose: () => void;
  onDone: () => void;
}) {
  return (
    <AlertDialog open={worktree !== null} onOpenChange={(open) => !open && onClose()}>
      {worktree && (
        <RemovalBody
          key={worktree.path}
          dir={dir}
          worktree={worktree}
          onClose={onClose}
          onDone={onDone}
        />
      )}
    </AlertDialog>
  );
}
