import { OpenAIDark } from "@ridemountainpig/svgl-react";
import { ReplyIcon } from "lucide-react";

import { Badge } from "@kira/ui/components/badge";
import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
import { Button } from "@kira/ui/components/button";
import { Message, MessageContent } from "@kira/ui/components/message";

/** A question for Codex inside a session of Claude, and its answer. */
export function GuestChat() {
  return (
    <>
      <Message>
        <MessageContent>
          <Bubble variant="ghost">
            <BubbleContent>
              Coupons are applied to the total, and expired codes are rejected. The tests pass.
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
      <div data-part="guest" className="flex flex-col gap-3">
        <Message align="end">
          <MessageContent>
            <Badge variant="outline" className="self-end">
              <OpenAIDark aria-hidden="true" className="size-3.5 shrink-0" />
              Codex
            </Badge>
            <Bubble align="end" variant="secondary">
              <BubbleContent>Could a coupon be used twice?</BubbleContent>
            </Bubble>
          </MessageContent>
        </Message>
        <section className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm">
          <header className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
            <OpenAIDark aria-hidden="true" className="size-3.5 shrink-0" />
            Codex
          </header>
          <p>
            Yes. Two orders sent at the same time both see the code as unused. Mark it as used in
            the same transaction that creates the order.
          </p>
          <footer>
            <Button variant="outline" size="sm">
              <ReplyIcon />
              Send to Claude
            </Button>
          </footer>
        </section>
      </div>
    </>
  );
}
