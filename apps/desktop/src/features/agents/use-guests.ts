import { useMemo } from "react";

import { defaultChoice } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import type { ProviderId } from "@kira/ipc";

import { usePreferences } from "../preferences/store";
import { useEnabledProviders } from "./store";

/** Another agent that can help in a session without changing its files. */
export interface GuestOption {
  id: ProviderId;
  name: string;
  /** The model it will use: the saved one if it is of this agent, or else its first. */
  choice: ModelChoice;
  images: boolean;
}

/** The agents that can be guests in a session of `own`; none while there is no session. */
export function useGuests(own: ProviderId | null): GuestOption[] {
  const enabled = useEnabledProviders();
  const saved = usePreferences((state) => state.saved);
  return useMemo(() => {
    if (own === null || enabled === null) {
      return [];
    }
    return enabled.providers.flatMap((item) => {
      const choice = defaultChoice(saved, [item]);
      return item.id !== own && choice && item.capabilities.permission_modes.includes("plan")
        ? [
            {
              id: item.id,
              name: enabled.names[item.id] ?? item.id,
              choice,
              images: item.capabilities.images,
            },
          ]
        : [];
    });
  }, [own, enabled, saved]);
}
