import { useMemo } from "react";

import { guestChoice } from "#lib/models";
import type { GuestChoice } from "#lib/models";
import type { ProviderId, SessionId } from "@kira/ipc";

import { usePreferences } from "../preferences/store";
import { useGuestModels } from "./guest-models";
import { useEnabledProviders } from "./store";

/** An agent that can do a task of a session or review its changes. */
export interface GuestOption {
  id: ProviderId;
  name: string;
  /** The model and effort it will use: those chosen in the session, or else its defaults. */
  choice: GuestChoice;
}

/**
 * The agents that can do tasks of `session`, or of a new one if `null`. Also another one like its
 * own, which uses the model of the session, `own`, unless another was chosen for its tasks.
 */
export function useTaskAgents(session: SessionId | null, own: GuestChoice | null): GuestOption[] {
  const enabled = useEnabledProviders();
  const saved = usePreferences((state) => state.saved);
  const chosen = useGuestModels(session);
  return useMemo(
    () =>
      (enabled?.providers ?? []).flatMap((item) => {
        const choice = guestChoice(saved, item, chosen?.[item.id], own);
        return choice && item.capabilities.permission_modes.includes("plan")
          ? [{ id: item.id, name: enabled?.names[item.id] ?? item.id, choice }]
          : [];
      }),
    [own, enabled, saved, chosen],
  );
}

/** The agents that can review the changes of `session`: all but its own. */
export function useGuests(session: SessionId, own: ProviderId): GuestOption[] {
  const agents = useTaskAgents(session, null);
  return useMemo(() => agents.filter((item) => item.id !== own), [agents, own]);
}
