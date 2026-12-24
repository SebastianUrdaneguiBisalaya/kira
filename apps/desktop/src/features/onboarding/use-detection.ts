import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { git } from "@kira/ipc";
import type { Tools } from "@kira/ipc";

import { detectAgents, useAgents } from "../agents/store";

/** The agent CLIs and developer tools installed; `null` while looking. */
export function useDetection() {
  const agents = useAgents((state) => (state.looking ? null : state.agents));
  const [tools, setTools] = useState<Tools | null>(null);
  const load = useCallback(async () => {
    const [foundTools] = await Promise.all([git.tools(), detectAgents()]);
    setTools(foundTools);
  }, []);
  useOnMount(load);
  const detect = () => {
    setTools(null);
    load().catch((error: unknown) => console.error(error));
  };
  return { agents, tools, detect };
}
