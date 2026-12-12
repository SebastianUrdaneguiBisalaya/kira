import { Trash2Icon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { IconButton } from "#components/icon-button";
import { git } from "@kira/ipc";
import type { Project, Worktree } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";

import { useText } from "../preferences/store";
import { useProjectDialog } from "./dialog-store";
import { WorktreeRemoval, worktreeName } from "./worktree-removal";

function WorktreesBody({ project }: { project: Project }) {
  const t = useText();
  const [trees, setTrees] = useState<Worktree[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [removing, setRemoving] = useState<Worktree | null>(null);

  useEffect(() => {
    let current = true;
    git.worktrees(project.path).then(
      (found) => {
        if (current) {
          setTrees(found);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed(true);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [project.path]);

  const stopRemoving = useCallback(() => setRemoving(null), []);
  const removed = useCallback(() => {
    git.worktrees(project.path).then(setTrees, (error: unknown) => console.error(error));
  }, [project.path]);

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("projects.worktrees.title", { name: project.name })}</DialogTitle>
      </DialogHeader>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("projects.worktrees.failed")}
        </p>
      )}
      {trees && trees.length <= 1 && (
        <p className="text-sm text-muted-foreground">{t("projects.worktrees.empty")}</p>
      )}
      <ul className="flex max-h-80 [scrollbar-gutter:stable] flex-col gap-1 overflow-auto">
        {trees?.map((tree) => (
          <li key={tree.path} className="flex items-center gap-2 rounded-md border p-2">
            <div className="min-w-0 flex-1">
              <p className="flex items-center gap-2 text-sm">
                <span className="truncate">{worktreeName(tree)}</span>
                {tree.main && <Badge variant="secondary">{t("projects.worktrees.main")}</Badge>}
              </p>
              <p className="truncate text-2xs text-muted-foreground">{tree.path}</p>
            </div>
            {!tree.main && (
              <IconButton
                label={t("projects.worktrees.remove", { name: worktreeName(tree) })}
                onClick={() => setRemoving(tree)}
              >
                <Trash2Icon />
              </IconButton>
            )}
          </li>
        ))}
      </ul>
      <WorktreeRemoval
        dir={project.path}
        worktree={removing}
        onClose={stopRemoving}
        onDone={removed}
      />
    </>
  );
}

/** The worktrees of a project, and the removal of the ones that are not its main folder. */
export function WorktreesDialog() {
  const project = useProjectDialog((state) =>
    state.dialog?.kind === "worktrees" ? state.dialog.project : null,
  );
  const close = useProjectDialog((state) => state.close);
  return (
    <Dialog open={project !== null} onOpenChange={(open) => !open && close()}>
      <DialogContent>
        {project && <WorktreesBody key={project.id} project={project} />}
      </DialogContent>
    </Dialog>
  );
}
