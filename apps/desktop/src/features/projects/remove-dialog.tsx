import { useNavigate } from "@tanstack/react-router";
import { useCallback, useState } from "react";

import { projects } from "@kira/ipc";
import type { CommandError, Project } from "@kira/ipc";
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

import { dismissProject } from "../notifications/toasts";
import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { useSessions } from "../sessions/store";
import { useTerminals } from "../terminal/store";
import { useProjectDialog } from "./dialog-store";

function RemoveBody({ project }: { project: Project }) {
  const t = useText();
  const navigate = useNavigate();
  const close = useProjectDialog((state) => state.close);
  // Set when a worktree holds work that would be lost: the user must then type the project's name.
  const [unsaved, setUnsaved] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await projects.remove(project.id, unsaved ? "discardChanges" : "safe");
      useSessions.getState().touch();
      dismissProject(project.id);
      // The terminals of its sessions end with them.
      useTerminals.getState().dropProject(project.id);
      // Its sessions are gone: leave the one that was open.
      if (useLive.getState().session?.projectId === project.id) {
        await navigate({ to: "/" });
      }
      close();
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
  }, [project.id, unsaved, navigate, close]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>
          {t(unsaved ? "projects.remove.unsaved.title" : "projects.remove.title")}
        </AlertDialogTitle>
        <AlertDialogDescription>
          {t(unsaved ? "projects.remove.unsaved.description" : "projects.remove.description", {
            name: project.name,
          })}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {unsaved && (
        <Field>
          <FieldLabel htmlFor="project-typed-name">
            {t("session.delete.type", { name: project.name })}
          </FieldLabel>
          <Input
            id="project-typed-name"
            required
            autoComplete="off"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </Field>
      )}
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("projects.remove.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy || (unsaved && typed !== project.name)}
          onClick={(event) => {
            // Stays open until the project is removed, or shows why it was not.
            event.preventDefault();
            void remove();
          }}
        >
          {t(unsaved ? "projects.remove.discard" : "projects.remove.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** Confirms forgetting a project. Its folder is never touched. */
export function RemoveDialog() {
  const project = useProjectDialog((state) =>
    state.dialog?.kind === "remove" ? state.dialog.project : null,
  );
  const close = useProjectDialog((state) => state.close);
  return (
    <AlertDialog open={project !== null} onOpenChange={(open) => !open && close()}>
      {project && <RemoveBody key={project.id} project={project} />}
    </AlertDialog>
  );
}
