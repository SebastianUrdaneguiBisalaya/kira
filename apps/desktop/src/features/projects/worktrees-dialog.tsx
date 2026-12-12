import { Trash2Icon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { IconButton } from "#components/icon-button";
import { git, sessions } from "@kira/ipc";
import type { Project, SessionRecord, Worktree } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";

import { useText } from "../preferences/store";
import { useProjectDialog } from "./dialog-store";
import { WorktreeRemoval, worktreeName } from "./worktree-removal";

/** Sessions read per page while looking for the ones that work in a worktree. */
const PAGE = 100;

/** A folder compared without its trailing separator, which the two sources may differ on. */
const folderKey = (path: string) => path.replace(/[\\/]+$/, "");

/** The sessions of the project, by the folder they work in. */
async function sessionsByFolder(project: Project) {
  const byFolder: Record<string, SessionRecord[]> = {};
  let after = null;
  do {
    // Each page needs the cursor of the one before, so they cannot run in parallel.
    // oxlint-disable-next-line no-await-in-loop
    const page = await sessions.list({ projectId: project.id, after, limit: PAGE });
    for (const session of page.items) {
      (byFolder[folderKey(session.workingDir)] ??= []).push(session);
    }
    after = page.next;
  } while (after !== null);
  return byFolder;
}

function WorktreesBody({ project }: { project: Project }) {
  const t = useText();
  const [trees, setTrees] = useState<Worktree[] | null>(null);
  // Sessions work in their own worktree: it goes when they are deleted, not from here.
  const [used, setUsed] = useState<Record<string, SessionRecord[]>>({});
  const [failed, setFailed] = useState(false);
  const [removing, setRemoving] = useState<Worktree | null>(null);

  const read = useCallback(
    async () => ({
      found: await git.worktrees(project.path),
      users: await sessionsByFolder(project),
    }),
    [project],
  );

  useEffect(() => {
    let current = true;
    read().then(
      ({ found, users }) => {
        if (current) {
          setTrees(found);
          setUsed(users);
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
  }, [read]);

  const inUse = useCallback((tree: Worktree) => used[folderKey(tree.path)] ?? [], [used]);
  const stopRemoving = useCallback(() => setRemoving(null), []);
  const removed = useCallback(() => {
    read().then(
      ({ found, users }) => {
        setTrees(found);
        setUsed(users);
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  }, [read]);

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
            {!tree.main && inUse(tree).length > 0 && (
              <p className="max-w-40 shrink-0 text-2xs text-muted-foreground">
                {t("projects.worktrees.inUse", {
                  titles: inUse(tree)
                    .map((s) => s.title)
                    .join(", "),
                })}
              </p>
            )}
            {!tree.main && inUse(tree).length === 0 && (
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
