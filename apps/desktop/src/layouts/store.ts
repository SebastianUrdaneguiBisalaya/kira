/** Which side areas of the app layout are visible. */
import { create } from "zustand";

interface LayoutState {
  sidebarOpen: boolean;
  panelOpen: boolean;
  settingsOpen: boolean;
  toggleSidebar: () => void;
  togglePanel: () => void;
  setSettingsOpen: (open: boolean) => void;
}

export const useLayout = create<LayoutState>()((set) => ({
  sidebarOpen: true,
  panelOpen: true,
  settingsOpen: false,
  toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
  togglePanel: () => set((state) => ({ panelOpen: !state.panelOpen })),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
}));
