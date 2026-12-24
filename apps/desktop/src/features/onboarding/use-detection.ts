import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { git, sessions } from "@kira/ipc";
import type { AgentCli, ProviderInfo, Tools } from "@kira/ipc";

/** The agent CLIs and developer tools installed, `null` while looking, and the agents' models. */
export function useDetection() {
  const [agents, setAgents] = useState<AgentCli[] | null>(null);
  const [tools, setTools] = useState<Tools | null>(null);
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const load = useCallback(async () => {
    const [foundAgents, foundTools, foundProviders] = await Promise.all([
      sessions.agentClis(),
      git.tools(),
      sessions.providers(),
    ]);
    setAgents(foundAgents);
    setTools(foundTools);
    setProviders(foundProviders);
  }, []);
  useOnMount(load);
  const detect = () => {
    setAgents(null);
    setTools(null);
    load().catch((error: unknown) => console.error(error));
  };
  return { agents, tools, providers, detect };
}
