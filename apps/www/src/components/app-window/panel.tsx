import {
  BotIcon,
  ChevronDownIcon,
  CloudUploadIcon,
  ExternalLinkIcon,
  FolderIcon,
  GitBranchIcon,
  GitCommitHorizontalIcon,
  SquareIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import { Textarea } from "@kira/ui/components/textarea";

import { tasks } from "./guest-chat";
import { AgentReview, ReviewBar } from "./review";
import { changes, moreChanges, session, subagents } from "./sample-data";
import type { Task } from "./task-card";
import { teamTasks } from "./team-chat";
import type { Scene } from "./window-frame";

function Section({ part, title, children }: { part: string; title: string; children: ReactNode }) {
  return (
    <section data-part={part} className="flex flex-col gap-2 border-b p-3 last:border-b-0">
      <h3 className="font-heading text-xs font-semibold text-muted-foreground">{title}</h3>
      {children}
    </section>
  );
}

const own = subagents.map(({ name, elapsed }) => ({ name, elapsed, Icon: BotIcon }));
const given = (list: Task[]) =>
  list
    .filter((task) => !task.done)
    .map(({ title, elapsed, Icon }) => ({ name: title, elapsed, Icon }));

/** What runs now: the subagents of the agent, the agents it gave tasks to, or both. */
const running = {
  working: own,
  guest: given(tasks),
  team: [...given(teamTasks), ...own],
};

/** The floating panel: where the session works, its subagents, what it changed and its review. */
export function Panel({ scene }: { scene: Scene }) {
  return (
    <aside
      data-part="panel"
      className="my-2 mr-2 w-80 shrink-0 self-start overflow-hidden rounded-xl bg-card ring-1 ring-foreground/10"
    >
      <Section part="workspace" title="Workspace">
        <p className="flex items-center gap-1.5 text-xs">
          <FolderIcon className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate">~/code/acme-store-worktrees/12-coupon-codes</span>
        </p>
        <p className="flex items-center gap-1.5 text-xs">
          <GitBranchIcon className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate">{session.branch}</span>
          <Badge variant="secondary">Worktree</Badge>
        </p>
        <Button variant="outline" size="sm" className="self-start">
          <ExternalLinkIcon />
          Open in editor
        </Button>
      </Section>
      {(scene === "working" || scene === "guest" || scene === "team") && (
        <Section part="subagents" title="Subagents">
          <ul className="flex flex-col gap-1.5">
            {running[scene].map(({ name, elapsed, Icon }) => (
              <li key={name} className="flex items-center gap-2 text-xs">
                <Icon className="size-3.5 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1 truncate">{name}</span>
                <span className="text-muted-foreground tabular-nums">{elapsed}</span>
                <Button variant="ghost" size="icon-xs" aria-label={`Stop ${name}`}>
                  <SquareIcon />
                </Button>
              </li>
            ))}
          </ul>
        </Section>
      )}
      <div data-part="git">
        <Section part="changes" title="Changes">
          <ul className="flex flex-col gap-1">
            {(scene === "team" ? [...changes, ...moreChanges] : changes).map((change) => (
              <li key={change.path} className="flex items-center gap-2 px-1.5 py-0.5 text-xs">
                <Checkbox checked aria-label={`Include ${change.path} in the commit`} />
                <span className="w-3 text-center font-mono text-muted-foreground">
                  {change.letter}
                </span>
                <span className="min-w-0 flex-1 truncate">{change.path}</span>
                <span className="text-success">+{change.added}</span>
                <span className="text-destructive">−{change.removed}</span>
              </li>
            ))}
          </ul>
          {scene === "review" && (
            <div data-part="agent-review" className="flex flex-col gap-2">
              <AgentReview />
              <ReviewBar ready={2} undecided={1} />
            </div>
          )}
          <Textarea
            readOnly
            rows={2}
            aria-label="Commit message"
            placeholder="Describe the change"
            className="min-h-0 resize-none text-xs"
          />
          <Button size="sm">
            <GitCommitHorizontalIcon />
            Commit
          </Button>
        </Section>
        <Section part="branch" title="Branch">
          <Button variant="outline" size="sm" className="justify-between gap-1 text-xs">
            <span className="flex min-w-0 items-center gap-1.5">
              <GitBranchIcon />
              <span className="truncate">{session.branch}</span>
            </span>
            <ChevronDownIcon />
          </Button>
          <Button variant="outline" size="sm">
            <CloudUploadIcon />
            Push 2 commits
          </Button>
        </Section>
        <Section part="pull-request" title="Pull request">
          <p className="flex items-center gap-1.5 text-xs">
            <span className="text-muted-foreground">#21</span>
            <span className="min-w-0 flex-1 truncate font-medium">Add coupon codes</span>
            <Badge variant="secondary">Open</Badge>
          </p>
        </Section>
      </div>
    </aside>
  );
}
