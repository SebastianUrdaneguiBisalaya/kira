/** Which project dialog is open. One set of dialogs serves the toolbar, the sidebar and the menus. */
import { create } from "zustand";

import type { Project } from "@kira/ipc";

/** What the user is doing to projects. */
export type ProjectDialog =
  | { kind: "create" }
  | { kind: "clone" }
  | { kind: "remove"; project: Project }
  | { kind: "worktrees"; project: Project }
  | { kind: "publish"; project: Project }
  | { kind: "deleteRepository"; project: Project };

interface DialogState {
  dialog: ProjectDialog | null;
  show: (dialog: ProjectDialog) => void;
  close: () => void;
}

export const useProjectDialog = create<DialogState>()((set) => ({
  dialog: null,
  show: (dialog) => set({ dialog }),
  close: () => set({ dialog: null }),
}));
