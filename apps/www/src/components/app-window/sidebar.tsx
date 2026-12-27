import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";
import {
  ChevronDownIcon,
  ChevronRightIcon,
  ChevronsUpDownIcon,
  CornerDownRightIcon,
  FolderPlusIcon,
  GitBranchIcon,
  GitPullRequestIcon,
  SearchIcon,
} from "lucide-react";
import type { CSSProperties, ReactNode } from "react";

import { Avatar, AvatarFallback } from "@kira/ui/components/avatar";
import { Button } from "@kira/ui/components/button";

import { doneCount, session as selected, user } from "./sample-data";
import type { Agent, Session, SessionLists } from "./sample-data";

const actions = [
  { label: "Add project", Icon: FolderPlusIcon },
  { label: "GitHub", Icon: GitPullRequestIcon },
];

const agents = {
  claude: { name: "Claude", Icon: ClaudeAI },
  codex: { name: "Codex", Icon: OpenAIDark },
};

function AgentIcon({ agent }: { agent: Agent }) {
  const { name, Icon } = agents[agent];
  return (
    <span className="ml-auto shrink-0 pl-1">
      <Icon aria-hidden="true" className="size-3.5" />
      <span className="sr-only">{name}</span>
    </span>
  );
}

/** The title of a state and how many sessions are in it. */
function Section({
  title,
  count,
  children,
}: {
  title: string;
  count: number;
  children?: ReactNode;
}) {
  return (
    <p className="flex h-7 shrink-0 items-center gap-1 px-2 font-medium text-muted-foreground">
      {title}
      <span className="ml-auto tabular-nums">{count}</span>
      {children}
    </p>
  );
}

/** A session and, under it, what other agents are doing for it. */
function SessionRows({ session, isWorking }: { session: Session; isWorking: boolean }) {
  const { project, tasks = [] } = session;
  return (
    <>
      <div
        className={`flex h-16 shrink-0 flex-col justify-center gap-0.5 rounded-md px-2 ${session.branch === selected.branch ? "bg-muted" : ""}`}
      >
        <span className="flex items-center gap-1.5 text-2xs text-muted-foreground">
          <Avatar aria-hidden="true" className="size-4 rounded-sm after:rounded-sm">
            <AvatarFallback
              style={{ "--project-hue": project.hue } as CSSProperties}
              className="rounded-sm bg-project text-[0.5rem] leading-none font-bold text-project-foreground"
            >
              {project.initials}
            </AvatarFallback>
          </Avatar>
          <span className="truncate">{project.name}</span>
          <span className="ml-auto shrink-0">{session.ago}</span>
        </span>
        <span
          className={`max-w-full self-start truncate text-sm ${isWorking ? "shimmer motion-reduce:shimmer-none" : ""}`}
        >
          {session.title}
        </span>
        <span className="flex items-center gap-1 text-2xs text-muted-foreground">
          <GitBranchIcon className="size-3 shrink-0" />
          <span className="truncate">{session.branch}</span>
          <AgentIcon agent={session.agent} />
        </span>
      </div>
      {tasks.map((task) => (
        <div
          key={task.title}
          className="flex h-7 shrink-0 items-center gap-1.5 pr-2 pl-4 text-muted-foreground"
        >
          <CornerDownRightIcon className="size-3 shrink-0" />
          <span className="shimmer truncate motion-reduce:shimmer-none">{task.title}</span>
          <AgentIcon agent={task.agent} />
        </div>
      ))}
    </>
  );
}

export function Sidebar({ lists }: { lists: SessionLists }) {
  const { waiting, working, done } = lists;
  return (
    <aside data-part="sidebar" className="flex w-64 shrink-0 flex-col gap-2 border-r p-2 text-xs">
      <div className="flex items-center gap-1">
        <Button variant="ghost" size="sm" className="min-w-0 flex-1 justify-start">
          All projects
          <ChevronsUpDownIcon className="ml-auto text-muted-foreground" />
        </Button>
        {actions.map(({ label, Icon }) => (
          <Button key={label} variant="ghost" size="icon-sm" aria-label={label}>
            <Icon />
          </Button>
        ))}
      </div>
      <Button
        variant="ghost"
        size="sm"
        className="w-full justify-start bg-muted/50 text-muted-foreground"
      >
        <SearchIcon />
        Search
      </Button>
      <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-hidden">
        <Section title="Waiting" count={waiting.length} />
        {waiting.map((session) => (
          <SessionRows key={session.title} session={session} isWorking={false} />
        ))}
        <Section title="Working" count={working.length} />
        {working.map((session) => (
          <SessionRows key={session.title} session={session} isWorking />
        ))}
        <Section title="Done" count={doneCount}>
          {done.length > 0 ? (
            <ChevronDownIcon className="size-3.5" />
          ) : (
            <ChevronRightIcon className="size-3.5" />
          )}
        </Section>
        {done.map((session) => (
          <SessionRows key={session.title} session={session} isWorking={false} />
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
