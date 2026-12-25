import { LoaderCircleIcon, SquareIcon } from "lucide-react";

import { ProviderIcon } from "#components/provider-icon";
import { sessions } from "@kira/ipc";
import type { SessionRecord } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useGuests } from "../agents/use-guests";
import { useChat } from "../chat/store";
import { useText } from "../preferences/store";
import { startReview, useReviewRuns } from "./review-run";

/** Asks another agent to review the changes, and says how it went. Hidden when there is no other. */
export function ReviewAgents({ session }: { session: SessionRecord }) {
  const t = useText();
  const guests = useGuests(session.id, session.provider);
  const run = useReviewRuns((state) => state.runs[session.id]);
  // The files would change under the reviewer.
  const busy = useChat((state) => (state.chats[session.id]?.state ?? "done") !== "done");

  if (run?.state === "running") {
    const label = t("review.agent.stop", { name: run.name });
    return (
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <LoaderCircleIcon className="size-3.5 shrink-0 animate-spin motion-reduce:animate-none" />
        <output className="min-w-0 flex-1 truncate">
          {t("review.agent.running", { name: run.name })}
        </output>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={label}
          title={label}
          onClick={() => {
            sessions.stopReview(session.id).catch((error: unknown) => console.error(error));
          }}
        >
          <SquareIcon />
        </Button>
      </div>
    );
  }
  if (guests.length === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1.5">
      {guests.map((guest) => (
        <Button
          key={guest.id}
          variant="outline"
          size="sm"
          disabled={busy}
          title={busy ? t("review.agent.busy") : undefined}
          onClick={() => void startReview(session, guest)}
        >
          <ProviderIcon provider={guest.id} className="size-3.5" />
          {t("review.agent.start", { name: guest.name })}
        </Button>
      ))}
      {run?.state === "done" && (
        <output className="text-xs text-muted-foreground">
          {run.found === 0
            ? t("review.agent.none", { name: run.name })
            : t("review.agent.found", { name: run.name, count: run.found })}
          {run.partial && ` ${t("review.agent.partial")}`}
        </output>
      )}
      {run?.state === "failed" && (
        <p role="alert" className="text-xs wrap-break-word text-destructive">
          {t("review.agent.failed", { name: run.name })} {run.reason}
        </p>
      )}
    </div>
  );
}
