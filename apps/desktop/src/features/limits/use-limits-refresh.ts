import { useEffect } from "react";

import { sessions } from "@kira/ipc";
import type { ProviderId } from "@kira/ipc";

import { useEnabledProviders } from "../agents/store";
import { loadLimits } from "./store";

async function refresh(provider: ProviderId) {
  try {
    await sessions.refreshLimits(provider);
  } finally {
    // Also after a failure: what was saved is no longer shown.
    await loadLimits();
  }
}

/**
 * Asks the agents in use for the limits of their accounts when the app opens and when its window
 * gets the focus, since they are also used outside Kira. The backend skips one asked a moment ago.
 */
export function useLimitsRefresh() {
  const enabled = useEnabledProviders();
  useEffect(() => {
    const refreshAll = () => {
      for (const { id } of enabled?.providers ?? []) {
        refresh(id).catch((error: unknown) => console.error(error));
      }
    };
    refreshAll();
    window.addEventListener("focus", refreshAll);
    return () => window.removeEventListener("focus", refreshAll);
  }, [enabled]);
}
