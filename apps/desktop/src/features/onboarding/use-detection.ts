import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { git, sessions } from "@kira/ipc";
import type { AgentCli, Tools } from "@kira/ipc";

/** The agent CLIs and developer tools installed; `null` while looking. */
export function useDetection() {
  const [agents, setAgents] = useState<AgentCli[] | null>(null);
  const [tools, setTools] = useState<Tools | null>(null);
  const load = useCallback(async () => {
    const [foundAgents, foundTools] = await Promise.all([sessions.agentClis(), git.tools()]);
    setAgents(foundAgents);
    setTools(foundTools);
  }, []);
  useOnMount(load);
  const detect = () => {
    setAgents(null);
    setTools(null);
    load().catch((error: unknown) => console.error(error));
  };
  return { agents, tools, detect };
}
