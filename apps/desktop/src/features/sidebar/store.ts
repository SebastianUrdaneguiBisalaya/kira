/** How the sidebar narrows and folds its list. */
import { create } from "zustand";

import type { ProjectId } from "@kira/ipc";

interface SidebarState {
  /** Only this project, or all of them. */
  project: ProjectId | null;
  /** Whether the sessions that are done are folded, as at first: they are many and need nothing. */
  doneFolded: boolean;
  setProject: (project: ProjectId | null) => void;
  toggleDone: () => void;
}

export const useSidebar = create<SidebarState>()((set) => ({
  project: null,
  doneFolded: true,
  setProject: (project) => set({ project }),
  toggleDone: () => set((state) => ({ doneFolded: !state.doneFolded })),
}));
