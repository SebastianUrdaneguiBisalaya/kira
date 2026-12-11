import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { sessions } from "@kira/ipc";
import type { AgentCli, ProviderInfo } from "@kira/ipc";

export interface Providers {
  providers: ProviderInfo[];
  /** Display name of each provider, as the detected agent calls itself. */
  names: Record<string, string>;
}

/** Read once per run: the providers do not change while the app is open, and every chat needs them. */
let found: Promise<Providers> | undefined;

function read() {
  found ??= Promise.all([sessions.providers(), sessions.agentClis()]).then(
    ([providers, agents]: [ProviderInfo[], AgentCli[]]) => ({
      providers: providers.filter((provider) => provider.problem === null),
      names: Object.fromEntries(agents.map((agent) => [agent.id, agent.name])),
    }),
  );
  // A failed read is not kept: the next chat asks again.
  found.catch(() => {
    found = undefined;
  });
  return found;
}

/** The usable providers with their models; `null` while they are read. */
export function useProviders() {
  const [value, setValue] = useState<Providers | null>(null);
  useOnMount(async () => {
    setValue(await read());
  });
  return value;
}
