import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type { MenuLabels, Theme } from "./bindings";

/** The native window around the interface. */
export const appWindow = {
  /** Matches the title bar to the interface. `system` follows the OS. */
  setTheme: (theme: Theme) => getCurrentWindow().setTheme(theme === "system" ? null : theme),
  /** Translates the menu bar. Does nothing where there is none. */
  setMenuLabels: (labels: MenuLabels) => invoke<void>("set_menu_labels", { labels }),
};
