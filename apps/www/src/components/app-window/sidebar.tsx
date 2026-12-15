import {
  CheckIcon,
  ChevronDownIcon,
  ClockIcon,
  FolderIcon,
  FolderPlusIcon,
  GitBranchIcon,
  GitPullRequestIcon,
  LoaderIcon,
  PlusIcon,
  SearchIcon,
} from "lucide-react";

import { Avatar, AvatarFallback } from "@kira/ui/components/avatar";
import { Button } from "@kira/ui/components/button";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { projects, session as selected, user } from "./sample-data";
import { StateDot } from "./state-dot";

const actions = [
  { label: "Add project", Icon: FolderPlusIcon },
  { label: "GitHub", Icon: GitPullRequestIcon },
];

const states = [
  { label: "Working", Icon: LoaderIcon },
  { label: "Waiting", Icon: ClockIcon },
  { label: "Done", Icon: CheckIcon },
];

export function Sidebar() {
  return (
    <aside data-part="sidebar" className="flex w-64 shrink-0 flex-col gap-2 border-r p-2 text-xs">
      <div className="flex items-center gap-1">
        {actions.map(({ label, Icon }) => (
          <Button key={label} variant="ghost" size="icon-sm" aria-label={label}>
            <Icon />
          </Button>
        ))}
        <Button variant="ghost" size="icon-sm" className="ml-auto" aria-label="Filter by project">
          <FolderIcon />
        </Button>
      </div>
      <ToggleGroup multiple size="sm" spacing={1} className="w-full">
        {states.map(({ label, Icon }) => (
          <ToggleGroupItem key={label} value={label} className="flex-1 gap-1 text-xs">
            <Icon />
            {label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <Button
        variant="ghost"
        size="sm"
        className="w-full justify-start bg-muted/50 text-muted-foreground"
      >
        <SearchIcon />
        Search
      </Button>
      <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-hidden">
        {projects.map((project) => (
          <div key={project.name} className="flex flex-col gap-1">
            <div className="flex h-7 items-center gap-1">
              <p className="flex min-w-0 flex-1 items-center gap-1 px-2 font-medium text-muted-foreground">
                <ChevronDownIcon className="size-3.5" />
                {project.name}
                <span className="ml-auto">{project.sessions.length}</span>
              </p>
              <Button variant="ghost" size="icon-sm" aria-label={`New session in ${project.name}`}>
                <PlusIcon />
              </Button>
            </div>
            {project.sessions.map((session) => (
              <div
                key={session.title}
                className={`flex h-11 flex-col justify-center gap-0.5 rounded-md px-2 ${session.title === selected.title ? "bg-muted" : ""}`}
              >
                <span className="flex items-center gap-2">
                  <StateDot state={session.state} />
                  <span className="truncate text-sm">{session.title}</span>
                  <span className="ml-auto text-2xs text-muted-foreground">{session.ago}</span>
                </span>
                <span className="flex items-center gap-1 pl-4 text-2xs text-muted-foreground">
                  <GitBranchIcon className="size-3 shrink-0" />
                  <span className="truncate">{session.branch}</span>
                </span>
              </div>
            ))}
          </div>
        ))}
      </div>
      <div className="flex items-center gap-2 border-t px-1 pt-3 pb-1">
        <Avatar size="sm">
          <AvatarFallback>{user.initials}</AvatarFallback>
        </Avatar>
        {user.name}
      </div>
    </aside>
  );
}
