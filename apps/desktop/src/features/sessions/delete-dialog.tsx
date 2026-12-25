import { useNavigate } from "@tanstack/react-router";
import { useCallback, useState } from "react";

import { sessions } from "@kira/ipc";
import type { CommandError, SessionRecord } from "@kira/ipc";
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

import { useDrafts } from "../chat/draft-store";
import { dismissSession } from "../notifications/toasts";
import { useText } from "../preferences/store";
import { useTerminals } from "../terminal/store";
import { useSessionActions } from "./actions";
import { useSelectedSession } from "./navigation";
import { useSessions } from "./store";

const lastSegment = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .at(-1) ?? path;

/** What identifies the worktree to the user: its branch, or its folder when it has none. */
const worktreeName = (session: SessionRecord) => session.branch ?? lastSegment(session.workingDir);

function DeleteBody({ session }: { session: SessionRecord }) {
  const t = useText();
  const navigate = useNavigate();
  const selected = useSelectedSession();
  const stop = useSessionActions((state) => state.stopDeleting);
  // Set when the worktree holds work that would be lost: the user must then type its name.
  const [unsaved, setUnsaved] = useState(false);
  const [typed, setTyped] = useState("");
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const name = worktreeName(session);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await sessions.delete(session.id, unsaved ? "discardChanges" : "safe");
      useSessions.getState().touch();
      dismissSession(session.id);
      // Its terminals end with it.
      useTerminals.getState().dropSession(session.id);
      useDrafts.getState().drop(session.id);
      if (selected === session.id) {
        await navigate({ to: "/" });
      }
      stop();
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
  }, [session.id, unsaved, selected, navigate, stop]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>
          {t(unsaved ? "session.delete.unsaved.title" : "session.delete.title")}
        </AlertDialogTitle>
        <AlertDialogDescription>
          {unsaved
            ? t("session.delete.unsaved.description", { name })
            : t("session.delete.description", { title: session.title })}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {unsaved && (
        <Field>
          <FieldLabel htmlFor="worktree-name">{t("session.delete.type", { name })}</FieldLabel>
          <Input
            id="worktree-name"
            required
            autoComplete="off"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </Field>
      )}
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("session.delete.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy || (unsaved && typed !== name)}
          onClick={(event) => {
            // Keeps the dialog open: it closes itself when the deletion is done.
            event.preventDefault();
            void remove();
          }}
        >
          {t(unsaved ? "session.delete.discard" : "session.delete.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** Confirms a deletion. Mounted once; opened from the sidebar, the palette and the header. */
export function DeleteDialog() {
  const session = useSessionActions((state) => state.deleting);
  const stop = useSessionActions((state) => state.stopDeleting);
  return (
    <AlertDialog open={session !== null} onOpenChange={(open) => !open && stop()}>
      {session && <DeleteBody key={session.id} session={session} />}
    </AlertDialog>
  );
}
