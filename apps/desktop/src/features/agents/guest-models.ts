/** What agents use for the tasks of a single session, chosen over the defaults of the settings. */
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

/** Stands for the session that the first message being written will create. */
const NEW = "new";

const useStore = create<GuestModels>()(() => ({ chosen: {} }));

async function read(session: SessionId) {
  const stored = await sessions.guestModels(session);
  useStore.setState(({ chosen }) => ({
    // One the user chose while it was read is newer.
    chosen: { ...chosen, [session]: { ...stored, ...chosen[session] } },
  }));
}

/** What was chosen in this session, or for a new one if `null`; `undefined` until they are read. */
export function useGuestModels(session: SessionId | null) {
  const models = useStore((state) => state.chosen[session ?? NEW]);
  const missing = models === undefined;
  useEffect(() => {
    if (session && missing) {
      read(session).catch((error: unknown) => console.error(error));
    }
  }, [session, missing]);
  return models;
}

/** Uses this model and effort for their agent in this session only, or in the next new one. */
export function chooseGuestModel(
  session: SessionId | null,
  { provider, model, effort }: GuestChoice,
) {
  const next: AgentModel = { model, effort };
  const key = session ?? NEW;
  useStore.setState(({ chosen }) => ({
    chosen: { ...chosen, [key]: { ...chosen[key], [provider]: next } },
  }));
  if (!session) {
    return;
  }
  sessions.setGuestModel(session, provider, next).catch((error: unknown) => console.error(error));
}

/**
 * Gives a session just created what was chosen while its first message was written.
 *
 * # Errors
 *
 * Rejects if it cannot be saved.
 */
export async function adoptGuestModels(session: SessionId) {
  const models = useStore.getState().chosen[NEW];
  if (!models) {
    return;
  }
  await Promise.all(
    Object.entries(models).map(([provider, model]) =>
      model ? sessions.setGuestModel(session, provider, model) : undefined,
    ),
  );
  useStore.setState(({ chosen }) => ({
    chosen: { ...chosen, [session]: models, [NEW]: undefined },
  }));
}
