import { getCurrentWindow } from "@tauri-apps/api/window";

import type { Theme } from "./bindings";

/** The native window around the interface. */
export const appWindow = {
  /** Matches the title bar to the interface. */
  setTheme: (theme: Theme) => getCurrentWindow().setTheme(theme),
};
