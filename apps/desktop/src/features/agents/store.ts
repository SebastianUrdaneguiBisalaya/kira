/** The agent CLIs of this computer and what the usable ones offer. */
import { useMemo } from "react";
import { create } from "zustand";

import { useOnMount } from "#hooks/use-on-mount";
import { sessions } from "@kira/ipc";
import type { AgentCli, ProviderId, ProviderInfo } from "@kira/ipc";

import { usePreferences } from "../preferences/store";

export interface Providers {
  providers: ProviderInfo[];
  /** Display name of each provider, as the detected agent calls itself. */
  names: Record<string, string>;
}

interface Agents {
  /** Every known agent; `null` until they are listed, which comes before `usable`. */
  agents: AgentCli[] | null;
  /** The installed ones Kira can run, with their models. */
  usable: Providers | null;
  looking: boolean;
}

export const useAgents = create<Agents>()(() => ({ agents: null, usable: null, looking: false }));

async function look() {
  useAgents.setState({ looking: true });
  try {
    const listed = sessions.agentClis().then((clis) => {
      // Shown while the providers, which take longer, are still asked.
      useAgents.setState({ agents: clis });
      return clis;
    });
    const [agents, found] = await Promise.all([listed, sessions.providers()]);
    const installed = new Set(agents.filter((agent) => agent.installed).map((agent) => agent.id));
    const providers = found.filter((item) => item.problem === null && installed.has(item.id));
    const names = Object.fromEntries(agents.map((agent) => [agent.id, agent.name]));
    useAgents.setState({ usable: { providers, names } });
  } finally {
    useAgents.setState({ looking: false });
  }
}

let current: Promise<void> | undefined;

/** Looks for the agents again. What was found before stays until it ends. */
export function detectAgents() {
  current ??= look().finally(() => {
    current = undefined;
  });
  return current;
}

/** Looks for them only if nobody did yet. */
async function ensureAgents() {
  if (!useAgents.getState().usable) {
    await detectAgents();
  }
}

const without = (usable: Providers, disabled: ProviderId[]): Providers => ({
  ...usable,
  providers: usable.providers.filter((provider) => !disabled.includes(provider.id)),
});

/** The usable providers with their models, also those turned off; `null` while they are read. */
export function useProviders() {
  useOnMount(ensureAgents);
  return useAgents((state) => state.usable);
}

/** The providers a new session can use: the usable ones that are not turned off. */
export function useEnabledProviders() {
  const usable = useProviders();
  const disabled = usePreferences((state) => state.saved?.disabledAgents);
  return useMemo(() => usable && without(usable, disabled ?? []), [usable, disabled]);
}

/** The same providers, for code outside components. */
export async function enabledProviders() {
  await ensureAgents();
  const { usable } = useAgents.getState();
  const disabled = usePreferences.getState().saved?.disabledAgents ?? [];
  return usable ? without(usable, disabled).providers : [];
}
