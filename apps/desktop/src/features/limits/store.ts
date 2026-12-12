/** The usage limits of each provider's account, as last reported. */
import { create } from "zustand";

import { sessions } from "@kira/ipc";
import type { ProviderLimits } from "@kira/ipc";

export const useLimits = create<{ providers: ProviderLimits[] }>()(() => ({ providers: [] }));

/** Reads them again: on start, and when a session reports new ones. */
export async function loadLimits() {
  useLimits.setState({ providers: await sessions.limits() });
}
