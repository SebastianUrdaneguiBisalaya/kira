/** Which side areas of the app layout are visible. */
import { create } from "zustand";

interface LayoutState {
  sidebarOpen: boolean;
  panelOpen: boolean;
  settingsOpen: boolean;
  /** The section the dialog opens on, or `null` for the first. */
  settingsSection: string | null;
  toggleSidebar: () => void;
  togglePanel: () => void;
  setSettingsOpen: (open: boolean, section?: string) => void;
}

export const useLayout = create<LayoutState>()((set) => ({
  sidebarOpen: true,
  panelOpen: true,
  settingsOpen: false,
  settingsSection: null,
  toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
  togglePanel: () => set((state) => ({ panelOpen: !state.panelOpen })),
  setSettingsOpen: (settingsOpen, section) =>
    set({ settingsOpen, settingsSection: settingsOpen ? (section ?? null) : null }),
}));
