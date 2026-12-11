import { CheckIcon, ClockIcon, FolderIcon, LoaderIcon } from "lucide-react";
import type { ReactNode } from "react";

import type { Project, SessionState } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useText } from "../preferences/store";
import { useSidebar } from "./store";

const stateIcons: { state: SessionState; icon: ReactNode }[] = [
  { state: "working", icon: <LoaderIcon /> },
  { state: "waiting", icon: <ClockIcon /> },
  { state: "done", icon: <CheckIcon /> },
];

const isState = (value: string): value is SessionState =>
  stateIcons.some((item) => item.state === value);

/** The project filter and the state toggles that narrow the list below them. */
export function Filters({ projects }: { projects: Project[] }) {
  const t = useText();
  const project = useSidebar((state) => state.project);
  const states = useSidebar((state) => state.states);
  const setProject = useSidebar((state) => state.setProject);
  const setStates = useSidebar((state) => state.setStates);

  return (
    <div className="flex items-center justify-between gap-1">
      <ToggleGroup
        multiple
        size="sm"
        spacing={1}
        value={states}
        onValueChange={(value) => setStates(value.filter(isState))}
      >
        {stateIcons.map(({ state, icon }) => (
          <Tooltip key={state}>
            <TooltipTrigger
              render={<ToggleGroupItem value={state} aria-label={t(`sidebar.state.${state}`)} />}
            >
              {icon}
            </TooltipTrigger>
            <TooltipContent side="bottom">{t(`sidebar.state.${state}`)}</TooltipContent>
          </Tooltip>
        ))}
      </ToggleGroup>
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
  );
}
