/** The session being renamed or deleted. One pair of dialogs serves the sidebar, palette and header. */
import { create } from "zustand";

import type { SessionRecord } from "@kira/ipc";

interface ActionsState {
  renaming: SessionRecord | null;
  deleting: SessionRecord | null;
  rename: (session: SessionRecord) => void;
  remove: (session: SessionRecord) => void;
  stopRenaming: () => void;
  stopDeleting: () => void;
}

export const useSessionActions = create<ActionsState>()((set) => ({
  renaming: null,
  deleting: null,
  rename: (renaming) => set({ renaming }),
  remove: (deleting) => set({ deleting }),
  stopRenaming: () => set({ renaming: null }),
  stopDeleting: () => set({ deleting: null }),
}));
