import { LoaderCircleIcon, ReplyIcon, SquareIcon } from "lucide-react";
import { memo, useState } from "react";
import type { ReactNode } from "react";

import { Markdown } from "#components/markdown";
import { sessions } from "@kira/ipc";
import type { ProviderId, SessionId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { AgentName, useAgentName } from "./agent-name";
import { sendMessage } from "./send";
import type { Guest } from "./store";

/** The frame that tells a guest's answer from those of the session's agent. */
function Frame({
  agent,
  action,
  children,
}: {
  agent: ProviderId;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm">
      <header className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
        <AgentName agent={agent} />
        {action && <span className="ml-auto">{action}</span>}
      </header>
      {children}
    </section>
  );
}

/** What a guest agent answered, with the button that gives it to the session's agent. */
export const GuestAnswer = memo(function GuestAnswer({
  session,
  agent,
  text,
}: {
  session: SessionId;
  agent: ProviderId;
  text: string;
}) {
  const t = useText();
  const own = useLive((state) => (state.session?.id === session ? state.session.provider : null));
  const ownName = useAgentName(own);
  const name = useAgentName(agent);
  const [sending, setSending] = useState(false);
  const [failed, setFailed] = useState(false);

  const forward = () => {
    setSending(true);
    setFailed(false);
    const message = `${t("chat.guest.forwarded", { name })}\n\n${text}`;
    sendMessage(session, message, [], null, () => {})
      .catch((error: unknown) => {
        console.error(error);
        setFailed(true);
      })
      .finally(() => setSending(false));
  };

  return (
    <Frame agent={agent}>
      <Markdown text={text} />
      {own !== null && (
        <footer className="flex items-center gap-2">
          <Button variant="outline" size="sm" disabled={sending} onClick={forward}>
            <ReplyIcon />
            {t("chat.guest.forward", { name: ownName })}
          </Button>
          {failed && <span className="text-destructive">{t("chat.send.failed")}</span>}
        </footer>
      )}
    </Frame>
  );
});

/** A guest agent answering now: what it wrote, what it is doing and a button that stops it. */
export function LiveGuest({ session, guest }: { session: SessionId; guest: Guest }) {
  const t = useText();
  const name = useAgentName(guest.agent);
  return (
    <Frame
      agent={guest.agent}
      action={
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={t("chat.guest.stop", { name })}
          title={t("chat.guest.stop", { name })}
          onClick={() => {
            sessions.stopGuest(session).catch((error: unknown) => console.error(error));
          }}
        >
          <SquareIcon />
        </Button>
      }
    >
      {guest.text !== "" && <Markdown text={guest.text} />}
      <p className="flex min-w-0 items-start gap-1.5 text-muted-foreground">
        <LoaderCircleIcon className="mt-0.75 size-3.5 shrink-0 animate-spin motion-reduce:animate-none" />
        <span className="min-w-0 wrap-anywhere">{guest.tool ?? t("chat.reasoning.thinking")}</span>
      </p>
    </Frame>
  );
}
