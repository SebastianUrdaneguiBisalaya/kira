import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";
import { BrainIcon, CheckIcon, HistoryIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
import { Button } from "@kira/ui/components/button";
import { Message, MessageContent } from "@kira/ui/components/message";
import {
  Trace,
  TraceDescription,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@kira/ui/components/trace";

import { Mention } from "./mention";
import { TaskCard } from "./task-card";
import type { Task } from "./task-card";

/** The tasks of the open session: one finished and two going on, each of these in its worktree. */
export const teamTasks: Task[] = [
  {
    agent: "Claude Code",
    Icon: ClaudeAI,
    title: "Look for ways to use a coupon twice",
    elapsed: "1:12",
    branch: null,
    done: true,
    text: "Found one: two open tabs can redeem the same code at the same time.",
  },
  {
    agent: "Codex",
    Icon: OpenAIDark,
    title: "Write the tests for expired codes",
    elapsed: "2:06",
    branch: "kira/task-2",
  },
  {
    agent: "Claude Code",
    Icon: ClaudeAI,
    title: "Document the coupon API",
    elapsed: "1:48",
    branch: "kira/task-3",
  },
];

function UserMessage({ children }: { children: ReactNode }) {
  return (
    <Message align="end">
      <MessageContent>
        <Bubble align="end" variant="secondary">
          <BubbleContent>{children}</BubbleContent>
        </Bubble>
        <Button variant="ghost" size="xs" disabled className="-mt-1 self-end text-muted-foreground">
          <HistoryIcon />
          Restore files
        </Button>
      </MessageContent>
    </Message>
  );
}

function Answer({ children }: { children: ReactNode }) {
  return (
    <Message>
      <MessageContent>
        <Bubble variant="ghost">
          <BubbleContent>{children}</BubbleContent>
        </Bubble>
      </MessageContent>
    </Message>
  );
}

function Tools({ tools }: { tools: { name: string; summary: string }[] }) {
  return (
    <Trace>
      {tools.map((tool) => (
        <TraceLine key={tool.name}>
          <TraceIcon>
            <CheckIcon />
          </TraceIcon>
          <TraceTitle>{tool.name}</TraceTitle>
          <TraceDescription className="min-w-0 truncate">{tool.summary}</TraceDescription>
        </TraceLine>
      ))}
    </Trace>
  );
}

/** A longer conversation: the work shared between agents, what one found and what came of it. */
export function TeamChat() {
  return (
    <>
      <UserMessage>
        <Mention name="Claude Code" Icon={ClaudeAI} /> check if a coupon can be used twice and{" "}
        <Mention name="Codex" Icon={OpenAIDark} /> write the tests for expired codes. Document the
        API too.
      </UserMessage>
      <Answer>I split it in three. While they work, I will add the discount to the total.</Answer>
      {teamTasks.map((task) => (
        <TaskCard key={task.title} task={task} />
      ))}
      <Answer>
        Claude Code found a real problem, so a code is now checked and saved in one transaction. The
        second tab gets “This code was already used”.
      </Answer>
      <Tools
        tools={[
          { name: "Edit", summary: "src/checkout/redeem.ts" },
          { name: "Bash", summary: "bun test checkout" },
        ]}
      />
      <Trace>
        <TraceLine status="running">
          <TraceIcon>
            <BrainIcon />
          </TraceIcon>
          <TraceTitle>Thinking…</TraceTitle>
        </TraceLine>
      </Trace>
    </>
  );
}
