/** How the sidebar narrows and folds its list. */
import { create } from "zustand";

import type { ProjectId, SessionState } from "@kira/ipc";

interface SidebarState {
  /** Only this project, or all of them. */
  project: ProjectId | null;
  /** Only sessions in these states; none selected means any. */
  states: SessionState[];
  /** Projects whose sessions are folded. */
  folded: Record<ProjectId, true>;
  setProject: (project: ProjectId | null) => void;
  setStates: (states: SessionState[]) => void;
  toggleFolded: (project: ProjectId) => void;
}

export const useSidebar = create<SidebarState>()((set) => ({
  project: null,
  states: [],
  folded: {},
  setProject: (project) => set({ project }),
  setStates: (states) => set({ states }),
  toggleFolded: (project) =>
    set((state) => {
      const { [project]: was, ...rest } = state.folded;
      return { folded: was ? rest : { ...rest, [project]: true } };
    }),
}));
