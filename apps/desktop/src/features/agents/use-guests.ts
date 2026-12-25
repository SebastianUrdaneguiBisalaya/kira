import { useMemo } from "react";

import { guestChoice } from "#lib/models";
import type { GuestChoice } from "#lib/models";
import type { ProviderId, SessionId } from "@kira/ipc";

import { usePreferences } from "../preferences/store";
import { useGuestModels } from "./guest-models";
import { useEnabledProviders } from "./store";

/** Another agent that can help in a session without changing its files. */
export interface GuestOption {
  id: ProviderId;
  name: string;
  /** The model and effort it will use: those chosen in the session, or else its defaults. */
  choice: GuestChoice;
  images: boolean;
}

/** The agents that can be guests in `session`, run by `own`; none while there is no session. */
export function useGuests(session: SessionId | null, own: ProviderId | null): GuestOption[] {
  const enabled = useEnabledProviders();
  const saved = usePreferences((state) => state.saved);
  const chosen = useGuestModels(session);
  return useMemo(() => {
    if (own === null || enabled === null) {
      return [];
    }
    return enabled.providers.flatMap((item) => {
      const choice = guestChoice(saved, item, chosen?.[item.id]);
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
  }, [own, enabled, saved, chosen]);
}
