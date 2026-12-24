/** Which changed file is open in the diff. */
import { create } from "zustand";

interface DiffState {
  /** The file and the session it was opened from; `null` while the diff is closed. */
  shown: { session: string; path: string } | null;
  show: (session: string, path: string) => void;
  close: () => void;
}

export const useDiff = create<DiffState>()((set) => ({
  shown: null,
  show: (session, path) => set({ shown: { session, path } }),
  close: () => set({ shown: null }),
}));
