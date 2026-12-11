/** What the app shows of the sessions: which one is open and when the lists must be read again. */
import { create } from "zustand";

import type { SessionId } from "@kira/ipc";

interface SessionsState {
  /** The session open in the main page. */
  selected: SessionId | null;
  /** The user is starting a new session. */
  creating: boolean;
  /** Grows whenever a session changes, so lists know to read again. */
  version: number;
  select: (id: SessionId) => void;
  startNew: () => void;
  touch: () => void;
}

export const useSessions = create<SessionsState>()((set) => ({
  selected: null,
  creating: false,
  version: 0,
  select: (selected) => set({ selected, creating: false }),
  startNew: () => set({ selected: null, creating: true }),
  touch: () => set((state) => ({ version: state.version + 1 })),
}));
