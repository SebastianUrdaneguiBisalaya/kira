/** What the chat says when a turn goes on without progress. */
import { HourglassIcon, RotateCwIcon } from "lucide-react";
import { useEffect, useState } from "react";

import { MessageScrollerItem } from "@kira/ui/components/message-scroller";

import { useText } from "../preferences/store";

const MINUTE = 60_000;
/** Minutes without a sign of the agent before the user is told. */
const QUIET_AFTER = 5;

/** The provider failed and the agent is trying again. */
export function RetryRow({ reason }: { reason: string | null }) {
  const t = useText();
  return (
    <output className="flex items-start gap-2 text-sm text-muted-foreground">
      <RotateCwIcon className="mt-0.5 size-4 shrink-0" />
      <span className="min-w-0 wrap-anywhere">
        {t("chat.retrying")}
        {reason && ` ${reason}`}
      </span>
    </output>
  );
}

/** Tells that the agent has been silent for minutes. Nothing is stopped: a long command is silent too. */
export function QuietItem({ since }: { since: number }) {
  const t = useText();
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), MINUTE / 2);
    return () => clearInterval(timer);
  }, []);

  const minutes = Math.floor((now - since) / MINUTE);
  if (minutes < QUIET_AFTER) {
    return null;
  }
  return (
    <MessageScrollerItem messageId="quiet">
      <output className="flex items-start gap-2 text-sm text-muted-foreground">
        <HourglassIcon className="mt-0.5 size-4 shrink-0" />
        <span className="min-w-0">{t("chat.quiet", { count: minutes })}</span>
      </output>
    </MessageScrollerItem>
  );
}
