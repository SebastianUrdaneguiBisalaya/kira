import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";
import { CheckIcon, ChevronRightIcon } from "lucide-react";
import type { ComponentType, SVGProps } from "react";

import { Badge } from "@kira/ui/components/badge";
import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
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

const tasks = [
  { agent: "Claude Code", Icon: ClaudeAI, title: "Test expired and reused codes" },
  { agent: "Codex", Icon: OpenAIDark, title: "Look for ways to use a coupon twice" },
];

/** A message that shares work between two agents, their tasks and the answer with both results. */
export function GuestChat() {
  return (
    <div data-part="guest" className="flex flex-col gap-3">
      <Message align="end">
        <MessageContent>
          <Bubble align="end" variant="secondary">
            <BubbleContent>
              <Mention name="Claude Code" Icon={ClaudeAI} /> test the coupons and{" "}
              <Mention name="Codex" Icon={OpenAIDark} /> check if one can be used twice
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
      {tasks.map(({ agent, Icon, title }) => (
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
              <CheckIcon />
              Done
            </Badge>
          </header>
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
              Claude Code’s tests pass. Codex found that two orders sent at the same time can use
              the same code: mark it as used in the transaction that creates the order.
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
    </div>
  );
}
