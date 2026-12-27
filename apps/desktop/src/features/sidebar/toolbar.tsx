import { useNavigate } from "@tanstack/react-router";
import { DownloadIcon, FolderIcon, FolderPlusIcon, GitPullRequestIcon } from "lucide-react";
import { useCallback } from "react";

import { IconButton } from "#components/icon-button";
import type { Project } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useText } from "../preferences/store";
import { useAddProject } from "../projects/add-project";
import { useProjectDialog } from "../projects/dialog-store";
import { ProjectSelector } from "./project-selector";
import { useSidebar } from "./store";

/** Which project to list, how to add one and its GitHub page, in one row. */
export function Toolbar({ projects }: { projects: Project[] }) {
  const t = useText();
  const addProject = useAddProject();
  const project = useSidebar((state) => state.project);
  const showProjectDialog = useProjectDialog((state) => state.show);
  const navigate = useNavigate();
  // The project the list is narrowed to, or the first one.
  const githubProject = project ?? projects[0]?.id;
  const openGitHub = useCallback(() => {
    if (githubProject) {
      void navigate({
        to: "/github/$projectId",
        params: { projectId: githubProject },
        search: { kind: "issues", number: undefined },
      });
    }
  }, [navigate, githubProject]);

  return (
    <div className="flex items-center gap-1">
      <ProjectSelector />
      <DropdownMenu>
        <Tooltip>
          <TooltipTrigger
            render={
              <DropdownMenuTrigger
                render={
                  <Button variant="ghost" size="icon-sm" aria-label={t("sidebar.addProject")} />
                }
              />
            }
          >
            <FolderPlusIcon />
          </TooltipTrigger>
          <TooltipContent side="bottom">{t("sidebar.addProject")}</TooltipContent>
        </Tooltip>
        <DropdownMenuContent align="start" className="min-w-[11.2rem]">
          <DropdownMenuItem onClick={() => void addProject()}>
            <FolderIcon />
            {t("projects.open")}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => showProjectDialog({ kind: "create" })}>
            <FolderPlusIcon />
            {t("projects.create")}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => showProjectDialog({ kind: "clone" })}>
            <DownloadIcon />
            {t("projects.clone")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <IconButton
        label={t("sidebar.github")}
        disabled={githubProject === undefined}
        onClick={openGitHub}
      >
        <GitPullRequestIcon />
      </IconButton>
    </div>
  );
}
