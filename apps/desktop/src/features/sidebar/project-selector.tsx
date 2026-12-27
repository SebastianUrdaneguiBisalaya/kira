import { CheckIcon, ChevronsUpDownIcon, PlusIcon } from "lucide-react";
import { useCallback, useState } from "react";

import { IconButton } from "#components/icon-button";
import type { Project, ProjectId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";

import { useText } from "../preferences/store";
import { ProjectIcon } from "../projects/project-icon";
import { ProjectMenu } from "../projects/project-menu";
import { useProjects } from "../projects/store";
import { useStartNew } from "../sessions/navigation";
import { useSidebar } from "./store";

/** Which project the list shows, or all of them, and what can be done with each one. */
export function ProjectSelector() {
  const t = useText();
  const projects = useProjects((state) => state.all);
  // One whose folder is gone can only be removed.
  const available = useProjects((state) => state.available);
  const project = useSidebar((state) => state.project);
  const setProject = useSidebar((state) => state.setProject);
  const startNew = useStartNew();
  const [open, setOpen] = useState(false);
  const choose = useCallback(
    (id: ProjectId | null) => {
      setProject(id);
      setOpen(false);
    },
    [setProject],
  );
  const start = useCallback(
    (id: ProjectId) => {
      startNew(id);
      setOpen(false);
    },
    [startNew],
  );
  const close = useCallback(() => setOpen(false), []);
  const chosen = projects.find((item) => item.id === project);
  const name = chosen?.name ?? t("sidebar.filter.allProjects");

  const choice = (id: ProjectId | null, label: string, item?: Project, disabled = false) => (
    <Button
      variant="ghost"
      size="sm"
      className="min-w-0 flex-1 justify-start font-normal"
      aria-pressed={project === id}
      disabled={disabled}
      onClick={() => choose(id)}
    >
      <CheckIcon className={project === id ? "" : "invisible"} />
      {item && <ProjectIcon project={item} />}
      <span className="truncate">{label}</span>
    </Button>
  );

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="sm"
            className="min-w-0 flex-1 justify-start"
            aria-label={`${t("sidebar.filter.project")}: ${name}`}
          />
        }
      >
        {chosen && <ProjectIcon project={chosen} />}
        <span className="truncate">{name}</span>
        <ChevronsUpDownIcon className="ml-auto text-muted-foreground" />
      </PopoverTrigger>
      <PopoverContent
        align="start"
        className="max-h-96 [scrollbar-gutter:stable] gap-0.5 overflow-auto p-1"
      >
        <div className="flex">{choice(null, t("sidebar.filter.allProjects"))}</div>
        {projects.map((item) => {
          const isAvailable = available.some((other) => other.id === item.id);
          return (
            <div key={item.id} className="flex items-center gap-0.5">
              {choice(item.id, item.name, item, !isAvailable)}
              {isAvailable && (
                <IconButton
                  label={t("sidebar.newSessionIn", { name: item.name })}
                  onClick={() => start(item.id)}
                >
                  <PlusIcon />
                </IconButton>
              )}
              <ProjectMenu project={item} onChoose={close} />
            </div>
          );
        })}
      </PopoverContent>
    </Popover>
  );
}
