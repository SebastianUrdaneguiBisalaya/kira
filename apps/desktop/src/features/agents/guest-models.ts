/** What guest agents use in a single session, chosen over the defaults of the settings. */
import { useEffect } from "react";
import { create } from "zustand";

import type { GuestChoice } from "#lib/models";
import { sessions } from "@kira/ipc";
import type { AgentModel, ProviderId, SessionId } from "@kira/ipc";

type Models = Partial<Record<ProviderId, AgentModel>>;

interface GuestModels {
  /** By session; one that is missing was not read yet. */
  chosen: Record<SessionId, Models | undefined>;
}

const useStore = create<GuestModels>()(() => ({ chosen: {} }));

async function read(session: SessionId) {
  const stored = await sessions.guestModels(session);
  useStore.setState(({ chosen }) => ({
    // One the user chose while it was read is newer.
    chosen: { ...chosen, [session]: { ...stored, ...chosen[session] } },
  }));
}

/** What was chosen in this session; `undefined` until they are read. */
export function useGuestModels(session: SessionId | null) {
  const models = useStore((state) => (session ? state.chosen[session] : undefined));
  const missing = models === undefined;
  useEffect(() => {
    if (session && missing) {
      read(session).catch((error: unknown) => console.error(error));
    }
  }, [session, missing]);
  return models;
}

/** Uses this model and effort for their agent in this session only. */
export function chooseGuestModel(session: SessionId, { provider, model, effort }: GuestChoice) {
  const next: AgentModel = { model, effort };
  useStore.setState(({ chosen }) => ({
    chosen: { ...chosen, [session]: { ...chosen[session], [provider]: next } },
  }));
  sessions.setGuestModel(session, provider, next).catch((error: unknown) => console.error(error));
}
