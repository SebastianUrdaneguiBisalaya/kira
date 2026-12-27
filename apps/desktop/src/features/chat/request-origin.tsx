import { ProviderIcon } from "#components/provider-icon";
import type { Subagent, SubagentId } from "@kira/ipc";

import { useText } from "../preferences/store";
import { useAgentName } from "./agent-name";

/** Which agent asks, when it is not the one of the session: with its icon if it is another CLI. */
export function RequestOrigin({ id, subagents }: { id: SubagentId; subagents: Subagent[] }) {
  const t = useText();
  const subagent = subagents.find((item) => item.id === id);
  const agent = subagent?.agent ?? null;
  const agentName = useAgentName(agent);
  const title = subagent?.name ?? id;
  return (
    <p className="flex min-w-0 items-center gap-1.5 text-muted-foreground">
      {agent && <ProviderIcon provider={agent} className="size-3.5 shrink-0" />}
      <span className="min-w-0 wrap-anywhere">
        {t("chat.approval.fromSubagent", { name: agent ? `${agentName} · ${title}` : title })}
      </span>
    </p>
  );
}
