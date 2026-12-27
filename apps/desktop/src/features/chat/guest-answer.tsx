import { memo } from "react";

import { Markdown } from "#components/markdown";
import type { ProviderId } from "@kira/ipc";

import { AgentName } from "./agent-name";

/** What another agent answered in the chat itself, as older versions did. */
export const GuestAnswer = memo(function GuestAnswer({
  agent,
  text,
}: {
  agent: ProviderId;
  text: string;
}) {
  return (
    <section className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm">
      <header className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
        <AgentName agent={agent} />
      </header>
      <Markdown text={text} />
    </section>
  );
});
