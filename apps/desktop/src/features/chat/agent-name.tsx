import { ProviderIcon } from "#components/provider-icon";
import type { ProviderId } from "@kira/ipc";

import { useProviders } from "../agents/store";

/** What an agent calls itself. */
export function useAgentName(agent: ProviderId | null) {
  const names = useProviders()?.names;
  return agent === null ? "" : (names?.[agent] ?? agent);
}

/** An agent's logo and name. */
export function AgentName({ agent }: { agent: ProviderId }) {
  const name = useAgentName(agent);
  return (
    <>
      <ProviderIcon provider={agent} className="size-3.5 shrink-0" />
      {name}
    </>
  );
}
