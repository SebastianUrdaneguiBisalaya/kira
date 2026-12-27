import { OpenAIDark } from "@ridemountainpig/svgl-react";
import { PencilIcon, SendIcon, Trash2Icon, XIcon } from "lucide-react";

import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import { cn } from "@kira/ui/lib/utils";

import { comments, diff } from "./sample-data";
import type { Scene } from "./window-frame";

/** What the panel says of Codex reviewing the changes, once it has finished. */
export function AgentReview() {
  return (
    <div className="flex flex-col gap-1.5">
      <Button variant="outline" size="sm">
        <OpenAIDark aria-hidden="true" className="size-3.5" />
        Review with Codex
      </Button>
      <p className="text-xs text-muted-foreground">
        Comments by Codex on the diff: 3. Choose which ones to send.
      </p>
    </div>
  );
}

/** How many comments are ready for the agent, with the button that sends them. */
export function ReviewBar({ ready, undecided = 0 }: { ready: number; undecided?: number }) {
  return (
    <div data-part="review-bar" className="flex flex-col gap-1">
      {undecided > 0 && (
        <div className="flex items-center gap-2">
          <span className="min-w-0 flex-1 truncate text-xs text-muted-foreground">
            Not chosen: {undecided}
          </span>
          <Button variant="ghost" size="sm">
            Choose all
          </Button>
        </div>
      )}
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1 truncate text-xs text-muted-foreground">
          Comments to send: {ready}
        </span>
        <Button variant="ghost" size="icon-xs" aria-label="Discard comments">
          <Trash2Icon />
        </Button>
        <Button size="sm">
          <SendIcon />
          Send to the agent
        </Button>
      </div>
    </div>
  );
}

function CommentCard({ comment }: { comment: (typeof comments)[number] }) {
  return (
    <div
      data-part={comment.author ? "agent-comment" : "comment"}
      className="m-2 flex flex-col gap-2 rounded-lg border bg-card p-3 font-sans text-xs text-card-foreground"
    >
      <div className="flex min-h-6 items-center gap-1 text-muted-foreground">
        {comment.author && (
          <span className="mr-1 flex items-center gap-1 font-medium">
            <OpenAIDark aria-hidden="true" className="size-3.5 shrink-0" />
            {comment.author}
          </span>
        )}
        <span className="min-w-0 flex-1 truncate">Line {comment.line}</span>
        <Button variant="ghost" size="icon-xs" aria-label="Edit comment">
          <PencilIcon />
        </Button>
        <Button variant="ghost" size="icon-xs" aria-label="Discard comment">
          <Trash2Icon />
        </Button>
      </div>
      <p>{comment.body}</p>
      {comment.author && (
        <span className="flex items-center gap-2 text-muted-foreground">
          <Checkbox checked aria-label="Send to the agent" />
          Send to the agent
        </span>
      )}
    </div>
  );
}

/** Where the part of the diff that Codex comments on starts. */
const reviewed = diff.lines.findIndex((line) => line.code.includes("function summary"));

/**
 * The diff of a changed file, open over the conversation, with comments under its lines. The review
 * starts further down, so the comment of Codex fits.
 */
export function DiffDialog({ scene }: { scene: Scene }) {
  const lines = scene === "review" ? diff.lines.slice(reviewed) : diff.lines;
  return (
    <div className="absolute inset-0 bg-black/10 p-3 backdrop-blur-xs">
      <div className="relative flex h-full flex-col gap-3 rounded-xl bg-popover p-4 text-popover-foreground ring-1 ring-foreground/10">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Close"
          className="absolute top-2 right-2"
        >
          <XIcon />
        </Button>
        <p className="truncate pr-8 font-mono text-sm">{diff.path}</p>
        <div className="min-h-0 flex-1 overflow-hidden">
          <div className="overflow-hidden rounded-md border font-mono text-xs leading-5">
            {lines.map((line) => (
              <div key={`${line.kind}${line.number}`}>
                <div
                  className={cn(
                    "flex whitespace-pre",
                    line.kind === "+" && "bg-success/14",
                    line.kind === "-" && "bg-destructive/14",
                  )}
                >
                  <span
                    className={cn(
                      "w-10 shrink-0 pr-2 text-right text-muted-foreground tabular-nums",
                      line.kind === "+" && "bg-success/25",
                      line.kind === "-" && "bg-destructive/25",
                    )}
                  >
                    {line.number}
                  </span>
                  <span className="min-w-0 overflow-hidden pl-2 text-ellipsis">{line.code}</span>
                </div>
                {line.kind === "+" &&
                  comments
                    .filter((comment) => comment.line === line.number)
                    .map((comment) => <CommentCard key={comment.line} comment={comment} />)}
              </div>
            ))}
          </div>
        </div>
        <ReviewBar ready={2} />
      </div>
    </div>
  );
}
