/** When the session lists must be read again. Which session is open lives in the route. */
import { create } from "zustand";

interface SessionsState {
  /** Grows whenever a session changes, so lists know to read again. */
  version: number;
  touch: () => void;
}

export const useSessions = create<SessionsState>()((set) => ({
  version: 0,
  touch: () => set((state) => ({ version: state.version + 1 })),
}));
