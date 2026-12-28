import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { git } from "@kira/ipc";
import type { Tools } from "@kira/ipc";

import { detectAgents, useAgents } from "../agents/store";

/** The agent CLIs and developer tools of this computer, each checked on its own. */
export function useDetection() {
  // Listed before it is known what they offer, so they can be shown meanwhile.
  const agents = useAgents((state) => state.agents);
  const checkingAgents = useAgents((state) => state.looking || state.usable === null);
  // `null` while looking.
  const [tools, setTools] = useState<Tools | null>(null);
  // Looking again because the user asked.
  const [retrying, setRetrying] = useState(false);

  const load = useCallback(async () => {
    try {
      await Promise.all([git.tools().then(setTools), detectAgents()]);
    } finally {
      setRetrying(false);
    }
  }, []);
  useOnMount(load);

  const detect = () => {
    setTools(null);
    setRetrying(true);
    load().catch((error: unknown) => console.error(error));
  };
  return { agents, checkingAgents, tools, retrying, detect };
}
