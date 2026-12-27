import {
  CloudUploadIcon,
  EllipsisIcon,
  FolderGitIcon,
  GitBranchIcon,
  SquareArrowOutUpRightIcon,
  Trash2Icon,
} from "lucide-react";
import { useCallback, useState } from "react";

import { editors, git, github } from "@kira/ipc";
import type { Project } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";

import { usePreferences, useText } from "../preferences/store";
import { useProjectDialog } from "./dialog-store";
import type { ProjectDialog } from "./dialog-store";

/** The button with the menu of a project: open in the editor, start git, worktrees and remove. */
export function ProjectMenu({
  project,
  onChoose,
}: {
  project: Project;
  /** Called when something was chosen, to close what the menu is in. */
  onChoose: () => void;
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
  const ask = useCallback(
    (dialog: ProjectDialog) => {
      show(dialog);
      onChoose();
    },
    [show, onChoose],
  );
  const openEditor = useCallback(() => {
    onChoose();
    if (editor) {
      editors.open(editor, project.path).catch((error: unknown) => console.error(error));
    }
  }, [editor, project.path, onChoose]);
  const init = useCallback(() => {
    onChoose();
    git.init(project.path).catch((error: unknown) => console.error(error));
  }, [project.path, onChoose]);

  return (
    <DropdownMenu onOpenChange={checkGit}>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={t("projects.menu", { name: project.name })}
          />
        }
      >
        <EllipsisIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-auto min-w-44">
        {editor && (
          <DropdownMenuItem onClick={openEditor}>
            <SquareArrowOutUpRightIcon />
            {t("projects.menu.editor")}
          </DropdownMenuItem>
        )}
        {hasGit ? (
          <DropdownMenuItem onClick={() => ask({ kind: "worktrees", project })}>
            <GitBranchIcon />
            {t("projects.menu.worktrees")}
          </DropdownMenuItem>
        ) : (
          <DropdownMenuItem onClick={init}>
            <FolderGitIcon />
            {t("projects.menu.git")}
          </DropdownMenuItem>
        )}
        {hasGit && !onGitHub && (
          <DropdownMenuItem onClick={() => ask({ kind: "publish", project })}>
            <CloudUploadIcon />
            {t("projects.menu.publish")}
          </DropdownMenuItem>
        )}
        <DropdownMenuSeparator />
        {onGitHub && (
          <DropdownMenuItem
            variant="destructive"
            onClick={() => ask({ kind: "deleteRepository", project })}
          >
            <Trash2Icon />
            {t("projects.menu.deleteRepository")}
          </DropdownMenuItem>
        )}
        <DropdownMenuItem variant="destructive" onClick={() => ask({ kind: "remove", project })}>
          <Trash2Icon />
          {t("projects.menu.remove")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
