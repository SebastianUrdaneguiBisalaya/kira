import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";
import { ChevronRightIcon, GitBranchIcon, LoaderCircleIcon, SquareIcon } from "lucide-react";
import type { ComponentType, SVGProps } from "react";

import { Badge } from "@kira/ui/components/badge";
import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
import { Button } from "@kira/ui/components/button";
import { Message, MessageContent } from "@kira/ui/components/message";

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

/** An agent as the chat shows it inside a message. */
function Mention({ name, Icon }: { name: string; Icon: Icon }) {
  return (
    <Badge variant="outline" className="bg-background align-baseline">
      <Icon aria-hidden="true" />
      {name}
    </Badge>
  );
}

/** The task of each agent. The one that changes files has a branch of its own. */
export const tasks = [
  {
    agent: "Claude Code",
    Icon: ClaudeAI,
    title: "Look for ways to use a coupon twice",
    elapsed: "0:24",
    branch: null,
  },
  {
    agent: "Codex",
    Icon: OpenAIDark,
    title: "Write the tests for expired codes",
    elapsed: "0:21",
    branch: "kira/task-2",
  },
];

/** A message that shares work between two agents, and both working on their tasks. */
export function GuestChat() {
  return (
    <div data-part="guest" className="flex flex-col gap-3">
      <Message align="end">
        <MessageContent>
          <Bubble align="end" variant="secondary">
            <BubbleContent>
              <Mention name="Claude Code" Icon={ClaudeAI} /> check if a coupon can be used twice and{" "}
              <Mention name="Codex" Icon={OpenAIDark} /> write the tests for expired codes
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
      {tasks.map(({ agent, Icon, title, branch }) => (
        <section
          key={agent}
          className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm"
        >
          <header className="flex items-center gap-1.5">
            <span className="flex shrink-0 items-center gap-1.5 text-xs font-medium text-muted-foreground">
              <Icon aria-hidden="true" className="size-3.5 shrink-0" />
              {agent}
            </span>
            <span className="min-w-0 flex-1 truncate">{title}</span>
            <Badge variant="outline">
              <LoaderCircleIcon className="animate-spin motion-reduce:animate-none" />
              Working
            </Badge>
            <Button variant="ghost" size="icon-xs" aria-label={`Stop ${agent}: ${title}`}>
              <SquareIcon />
            </Button>
          </header>
          {branch && (
            <p className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
              <GitBranchIcon className="size-3.5 shrink-0" />
              <span className="truncate">{branch}</span>
            </p>
          )}
          <p className="flex items-center gap-1 text-xs text-muted-foreground">
            <ChevronRightIcon className="size-3.5" />
            What it wrote
          </p>
        </section>
      ))}
      <Message>
        <MessageContent>
          <Bubble variant="ghost">
            <BubbleContent>
              Both are working. I will put their results together when they finish.
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
    </div>
  );
}
