import { useNavigate } from "@tanstack/react-router";
import {
  CheckIcon,
  ClockIcon,
  DownloadIcon,
  FolderIcon,
  FolderPlusIcon,
  GitPullRequestIcon,
  LoaderIcon,
  PlusIcon,
} from "lucide-react";
import { useCallback } from "react";
import type { ReactNode } from "react";

import { IconButton } from "#components/icon-button";
import type { Project, SessionState } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useText } from "../preferences/store";
import { addProject } from "../projects/add-project";
import { useProjectDialog } from "../projects/dialog-store";
import { useStartNew } from "../sessions/navigation";
import { useSidebar } from "./store";

const stateIcons: { state: SessionState; icon: ReactNode }[] = [
  { state: "working", icon: <LoaderIcon /> },
  { state: "waiting", icon: <ClockIcon /> },
  { state: "done", icon: <CheckIcon /> },
];

const isState = (value: string): value is SessionState =>
  stateIcons.some((item) => item.state === value);

/** Two rows: where to start and which project, then which states to show. They fit the sidebar's width. */
export function Toolbar({ projects }: { projects: Project[] }) {
  const t = useText();
  const startNew = useStartNew();
  const project = useSidebar((state) => state.project);
  const states = useSidebar((state) => state.states);
  const setProject = useSidebar((state) => state.setProject);
  const setStates = useSidebar((state) => state.setStates);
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
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-1">
        <IconButton label={t("sidebar.newSession")} action="newSession" onClick={startNew}>
          <PlusIcon />
        </IconButton>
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
        <div className="ml-auto">
          <DropdownMenu>
            <Tooltip>
              <TooltipTrigger
                render={
                  <DropdownMenuTrigger
                    render={
                      <Button
                        variant={project ? "secondary" : "ghost"}
                        size="icon-sm"
                        aria-label={t("sidebar.filter.project")}
                      />
                    }
                  />
                }
              >
                <FolderIcon />
              </TooltipTrigger>
              <TooltipContent side="bottom">{t("sidebar.filter.project")}</TooltipContent>
            </Tooltip>
            <DropdownMenuContent align="end">
              <DropdownMenuRadioGroup
                value={project ?? ""}
                onValueChange={(value) => setProject(value === "" ? null : value)}
              >
                <DropdownMenuRadioItem value="">
                  {t("sidebar.filter.allProjects")}
                </DropdownMenuRadioItem>
                {projects.map((item) => (
                  <DropdownMenuRadioItem key={item.id} value={item.id}>
                    {item.name}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
      <ToggleGroup
        multiple
        size="sm"
        spacing={1}
        className="w-full"
        value={states}
        onValueChange={(value) => setStates(value.filter(isState))}
      >
        {stateIcons.map(({ state, icon }) => (
          <ToggleGroupItem key={state} value={state} className="flex-1 gap-1 text-xs">
            {icon}
            {t(`sidebar.state.${state}`)}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  );
}
