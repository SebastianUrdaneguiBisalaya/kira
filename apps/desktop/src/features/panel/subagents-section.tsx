import { BotIcon, SquareIcon } from "lucide-react";
import { useEffect, useState } from "react";

import { ProviderIcon } from "#components/provider-icon";
import { sessions } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useProviders } from "../agents/store";
import { useChat } from "../chat/store";
import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { PanelSection } from "./section";

/** `m:ss` since `since`. Ticks on its own, so only this text renders every second. */
function Elapsed({ since }: { since: number | undefined }) {
  const [now, setNow] = useState(() => Date.now());
  // Without a start time, counts from when it was first shown.
  const [shown] = useState(now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const seconds = Math.max(0, Math.floor((now - (since ?? shown)) / 1000));
  return (
    <span className="shrink-0 tabular-nums">
      {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
    </span>
  );
}

/** The subagents running now, with their time and a button that stops only one. */
export function SubagentsSection() {
  const t = useText();
  const session = useLive((state) => state.session);
  const chat = useChat((state) => (session ? state.chats[session.id] : undefined));
  const providers = useProviders();
  const canStop =
    providers?.providers.find((provider) => provider.id === session?.provider)?.capabilities
      .stop_subagents ?? false;
  if (!session) {
    return null;
  }
  const running = chat?.subagents ?? [];
  return (
    <PanelSection title={t("panel.subagents")}>
      {running.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("panel.subagents.none")}</p>
      ) : (
        <ul className="flex flex-col gap-1.5">
          {running.map((subagent) => (
            <li key={subagent.id} className="flex items-center gap-2 text-xs">
              {subagent.agent ? (
                <ProviderIcon provider={subagent.agent} className="size-3.5 shrink-0" />
              ) : (
                <BotIcon className="size-3.5 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 flex-1 truncate">{subagent.name}</span>
              <span className="text-muted-foreground">
                <Elapsed since={chat?.subagentSince[subagent.id]} />
              </span>
              {(canStop || subagent.agent !== null) && (
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={t("chat.subagent.stop", { name: subagent.name })}
                  onClick={() => {
                    sessions
                      .stopSubagent(session.id, subagent.id)
                      .catch((error: unknown) => console.error(error));
                  }}
                >
                  <SquareIcon />
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </PanelSection>
  );
}
