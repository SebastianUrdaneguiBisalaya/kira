import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";

import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
import { Message, MessageContent } from "@kira/ui/components/message";

import { Mention } from "./mention";
import { TaskCard } from "./task-card";
import type { Task } from "./task-card";

/** The task of each agent. The one that changes files has a branch of its own. */
export const tasks: Task[] = [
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
      {tasks.map((task) => (
        <TaskCard key={task.title} task={task} />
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
