import { BotIcon, SquareIcon } from "lucide-react";

import { sessions } from "@kira/ipc";
import type { SessionId, Subagent } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";

/** The subagents running now, each with a button that stops only it. */
export function SubagentBar({
  session,
  subagents,
  canStop,
}: {
  session: SessionId;
  subagents: Subagent[];
  /** The provider can stop one subagent without ending the session. */
  canStop: boolean;
}) {
  const t = useText();
  if (subagents.length === 0) {
    return null;
  }
  return (
    <ul aria-label={t("chat.subagents")} className="flex flex-col gap-1">
      {subagents.map((subagent) => (
        <li key={subagent.id} className="flex items-center gap-2 text-muted-foreground">
          <BotIcon className="size-3.5 shrink-0" />
          <span className="min-w-0 shimmer truncate motion-reduce:shimmer-none">
            {subagent.name}
          </span>
          {canStop && (
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label={t("chat.subagent.stop", { name: subagent.name })}
              onClick={() => {
                sessions
                  .stopSubagent(session, subagent.id)
                  .catch((error: unknown) => console.error(error));
              }}
            >
              <SquareIcon />
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}
