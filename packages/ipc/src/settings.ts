import { invoke } from "@tauri-apps/api/core";

import type { Settings } from "./bindings";

/** The user's preferences. */
export const settings = {
  get: () => invoke<Settings>("get_settings"),
  save: (value: Settings) => invoke<void>("save_settings", { settings: value }),
};
