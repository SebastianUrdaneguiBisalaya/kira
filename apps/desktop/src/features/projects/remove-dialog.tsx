import { useNavigate } from "@tanstack/react-router";
import { useCallback, useState } from "react";

import { projects } from "@kira/ipc";
import type { Project } from "@kira/ipc";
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

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { useSessions } from "../sessions/store";
import { useTerminals } from "../terminal/store";
import { useProjectDialog } from "./dialog-store";

function RemoveBody({ project }: { project: Project }) {
  const t = useText();
  const navigate = useNavigate();
  const close = useProjectDialog((state) => state.close);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await projects.remove(project.id);
      useSessions.getState().touch();
      // The terminals of its sessions end with them.
      useTerminals.getState().dropProject(project.id);
      // Its sessions are gone: leave the one that was open.
      if (useLive.getState().session?.projectId === project.id) {
        await navigate({ to: "/" });
      }
      close();
    } catch (error) {
      console.error(error);
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }, [project.id, navigate, close]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{t("projects.remove.title")}</AlertDialogTitle>
        <AlertDialogDescription>
          {t("projects.remove.description", { name: project.name })}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("projects.remove.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy}
          onClick={(event) => {
            // Stays open until the project is removed, or shows why it was not.
            event.preventDefault();
            void remove();
          }}
        >
          {t("projects.remove.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** Confirms forgetting a project. Its files are never touched. */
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
