import {
  CloudUploadIcon,
  FolderGitIcon,
  GitBranchIcon,
  SquareArrowOutUpRightIcon,
  Trash2Icon,
} from "lucide-react";
import { useCallback, useState } from "react";
import type { ReactElement, ReactNode } from "react";

import { editors, git, github } from "@kira/ipc";
import type { Project } from "@kira/ipc";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@kira/ui/components/context-menu";

import { usePreferences, useText } from "../preferences/store";
import { useProjectDialog } from "./dialog-store";

/** The menu of a project's row: open in the editor, start git, worktrees and remove. */
export function ProjectMenu({
  project,
  trigger,
  children,
}: {
  project: Project;
  /** The row the menu opens from. */
  trigger: ReactElement;
  children: ReactNode;
}) {
  const t = useText();
  const editor = usePreferences((state) => state.saved?.editor ?? null);
  const show = useProjectDialog((state) => state.show);
  // Checked when the menu opens: a folder without git offers to start one, and one without a
  // repository on GitHub offers to publish.
  const [hasGit, setHasGit] = useState(true);
  const [onGitHub, setOnGitHub] = useState(false);

  const checkGit = useCallback(
    (open: boolean) => {
      if (open) {
        git.worktrees(project.path).then(
          () => setHasGit(true),
          () => setHasGit(false),
        );
        github.fullName({ kind: "folder", path: project.path }).then(
          () => setOnGitHub(true),
          () => setOnGitHub(false),
        );
      }
    },
    [project.path],
  );
  const openEditor = useCallback(() => {
    if (editor) {
      editors.open(editor, project.path).catch((error: unknown) => console.error(error));
    }
  }, [editor, project.path]);
  const init = useCallback(() => {
    git.init(project.path).catch((error: unknown) => console.error(error));
  }, [project.path]);

  return (
    <ContextMenu onOpenChange={checkGit}>
      <ContextMenuTrigger render={trigger}>{children}</ContextMenuTrigger>
      <ContextMenuContent>
        {editor && (
          <ContextMenuItem onClick={openEditor}>
            <SquareArrowOutUpRightIcon />
            {t("projects.menu.editor")}
          </ContextMenuItem>
        )}
        {hasGit ? (
          <ContextMenuItem onClick={() => show({ kind: "worktrees", project })}>
            <GitBranchIcon />
            {t("projects.menu.worktrees")}
          </ContextMenuItem>
        ) : (
          <ContextMenuItem onClick={init}>
            <FolderGitIcon />
            {t("projects.menu.git")}
          </ContextMenuItem>
        )}
        {hasGit && !onGitHub && (
          <ContextMenuItem onClick={() => show({ kind: "publish", project })}>
            <CloudUploadIcon />
            {t("projects.menu.publish")}
          </ContextMenuItem>
        )}
        <ContextMenuSeparator />
        {onGitHub && (
          <ContextMenuItem
            variant="destructive"
            onClick={() => show({ kind: "deleteRepository", project })}
          >
            <Trash2Icon />
            {t("projects.menu.deleteRepository")}
          </ContextMenuItem>
        )}
        <ContextMenuItem variant="destructive" onClick={() => show({ kind: "remove", project })}>
          <Trash2Icon />
          {t("projects.menu.remove")}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
