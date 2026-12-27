import {
  CheckIcon,
  ChevronRightIcon,
  GitBranchIcon,
  LoaderCircleIcon,
  SquareIcon,
} from "lucide-react";
import type { ComponentType, SVGProps } from "react";

import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";

export type AgentIcon = ComponentType<SVGProps<SVGSVGElement>>;

export type Task = {
  agent: string;
  Icon: AgentIcon;
  title: string;
  elapsed: string;
  /** Only a task that changes files has one of its own. */
  branch: string | null;
  done?: boolean;
  /** What the agent wrote, when the card is unfolded. */
  text?: string;
};

/** A task that the agent of the session gave to another one. */
export function TaskCard({ task }: { task: Task }) {
  const { agent, Icon, title, branch, done, text } = task;
  return (
    <section className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm">
      <header className="flex items-center gap-1.5">
        <span className="flex shrink-0 items-center gap-1.5 text-xs font-medium text-muted-foreground">
          <Icon aria-hidden="true" className="size-3.5 shrink-0" />
          {agent}
        </span>
        <span className="min-w-0 flex-1 truncate">{title}</span>
        <Badge variant="outline">
          {done ? (
            <CheckIcon />
          ) : (
            <LoaderCircleIcon className="animate-spin motion-reduce:animate-none" />
          )}
          {done ? "Done" : "Working"}
        </Badge>
        {!done && (
          <Button variant="ghost" size="icon-xs" aria-label={`Stop ${agent}: ${title}`}>
            <SquareIcon />
          </Button>
        )}
      </header>
      {branch && (
        <p className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
          <GitBranchIcon className="size-3.5 shrink-0" />
          <span className="truncate">{branch}</span>
        </p>
      )}
      <p className="flex items-center gap-1 text-xs text-muted-foreground">
        <ChevronRightIcon className={text ? "size-3.5 rotate-90" : "size-3.5"} />
        What it wrote
      </p>
      {text && <p className="leading-relaxed">{text}</p>}
    </section>
  );
}
