import {
  BrainIcon,
  CheckIcon,
  FolderIcon,
  GitBranchIcon,
  HistoryIcon,
  ShieldQuestionIcon,
} from "lucide-react";

import { Badge } from "@kira/ui/components/badge";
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

import { Composer } from "./composer";
import { GuestChat } from "./guest-chat";
import { DiffDialog } from "./review";
import { project, session } from "./sample-data";
import { StateDot } from "./state-dot";
import { TeamChat } from "./team-chat";
import type { Scene } from "./window-frame";

const tools = [
  { name: "Read", summary: "src/checkout/total.ts" },
  { name: "Edit", summary: "src/checkout/coupon.ts" },
];

/** The start of the conversation, and the request that waits for the user or the work shared. */
function Conversation({ scene }: { scene: Scene }) {
  return (
    <>
      <Message align="end">
        <MessageContent>
          <Bubble align="end" variant="secondary">
            <BubbleContent>
              Add coupon codes to the checkout and reject the expired ones.
            </BubbleContent>
          </Bubble>
        </MessageContent>
      </Message>
      <div className="-mt-2 flex justify-end">
        <Button data-part="restore" variant="ghost" size="xs" className="text-muted-foreground">
          <HistoryIcon />
          Restore files
        </Button>
      </div>
      <Trace>
        <TraceLine>
          <TraceIcon>
            <BrainIcon />
          </TraceIcon>
          <TraceTitle>Thought for 4s</TraceTitle>
        </TraceLine>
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
      {scene === "guest" ? (
        <GuestChat />
      ) : (
        <>
          <Message>
            <MessageContent>
              <Bubble variant="ghost">
                <BubbleContent>
                  Coupons are applied to the total, and expired codes are rejected. I will run the
                  tests to check it.
                </BubbleContent>
              </Bubble>
            </MessageContent>
          </Message>
          <div
            data-part="approval"
            className="flex flex-col gap-2 rounded-xl border bg-card p-3 text-card-foreground"
          >
            <div className="flex items-center gap-2 font-medium">
              <ShieldQuestionIcon className="size-4 shrink-0 text-warning" />
              Do you want to allow this action?
            </div>
            <p className="break-words">
              <span className="font-medium">Bash</span>
              <span className="text-muted-foreground"> bun test checkout</span>
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <Button size="sm">Allow</Button>
              <Button size="sm" variant="secondary">
                Always allow
              </Button>
              <Button size="sm" variant="ghost">
                Deny
              </Button>
            </div>
          </div>
        </>
      )}
    </>
  );
}

/** The conversation of the open session, and what `scene` puts in it or over it. */
export function Chat({ scene }: { scene: Scene }) {
  const working = scene === "working" || scene === "guest" || scene === "team";
  return (
    <div className="relative flex min-w-0 flex-1 flex-col">
      <div
        data-part="header"
        className="flex h-9 shrink-0 items-center gap-3 overflow-hidden px-4 text-xs whitespace-nowrap text-muted-foreground"
      >
        <span className="flex items-center gap-1.5">
          <StateDot state={working ? "working" : "done"} />
          {working ? "Working" : "Done"}
        </span>
        <span className="flex items-center gap-1.5">
          <FolderIcon className="size-3.5" />
          {project.name}
        </span>
        <span className="flex min-w-0 items-center gap-1.5">
          <GitBranchIcon className="size-3.5 shrink-0" />
          <span className="truncate">{session.branch}</span>
          <Badge variant="secondary">Worktree</Badge>
        </span>
      </div>
      {/* Anchored to the end, like a conversation that has been scrolled to it. */}
      <div className="flex min-h-0 flex-1 flex-col justify-end overflow-hidden">
        <div
          data-part="timeline"
          className="mx-auto flex w-full max-w-3xl shrink-0 flex-col gap-3 px-4 py-3"
        >
          {scene === "team" ? <TeamChat /> : <Conversation scene={scene} />}
        </div>
      </div>
      <Composer scene={scene} working={working} />
      {(scene === "comments" || scene === "review") && <DiffDialog scene={scene} />}
    </div>
  );
}
