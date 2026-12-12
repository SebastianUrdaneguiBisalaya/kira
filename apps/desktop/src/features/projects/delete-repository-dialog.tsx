import { useCallback, useEffect, useMemo, useState } from "react";

import { github } from "@kira/ipc";
import type { GitHubTarget, Project } from "@kira/ipc";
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
import { useProjectDialog } from "./dialog-store";

function DeleteBody({ project }: { project: Project }) {
  const t = useText();
  const close = useProjectDialog((state) => state.close);
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: project.path }), [project]);
  // The repository's `owner/name`, which the user must type; `null` while it is read.
  const [name, setName] = useState<string | null>(null);
  const [missing, setMissing] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    github.fullName(target).then(
      (found) => {
        if (current) {
          setName(found);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setMissing(true);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [target]);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(null);
    try {
      // The backend compares it again: it never deletes on a name that differs.
      await github.deleteRepository(target, typed);
      close();
    } catch (error) {
      console.error(error);
      setFailed((error as { message?: string } | null)?.message ?? t("projects.repository.failed"));
    } finally {
      setBusy(false);
    }
  }, [target, typed, close, t]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{t("projects.repository.title")}</AlertDialogTitle>
        <AlertDialogDescription>
          {missing
            ? t("projects.repository.none")
            : name
              ? t("projects.repository.description", { name })
              : null}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {name && (
        <Field>
          <FieldLabel htmlFor="repository-typed-name">
            {t("projects.repository.type", { name })}
          </FieldLabel>
          <Input
            id="repository-typed-name"
            required
            autoComplete="off"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </Field>
      )}
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy || name === null || typed !== name}
          onClick={(event) => {
            // Stays open until GitHub deleted it, or shows why it did not.
            event.preventDefault();
            void remove();
          }}
        >
          {t("projects.repository.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** Deletes the project's repository on GitHub, only after its exact `owner/name` is typed. */
export function DeleteRepositoryDialog() {
  const project = useProjectDialog((state) =>
    state.dialog?.kind === "deleteRepository" ? state.dialog.project : null,
  );
  const close = useProjectDialog((state) => state.close);
  return (
    <AlertDialog open={project !== null} onOpenChange={(open) => !open && close()}>
      {project && <DeleteBody key={project.id} project={project} />}
    </AlertDialog>
  );
}
