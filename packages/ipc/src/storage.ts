import { invoke } from "@tauri-apps/api/core";

import type { Removal } from "./bindings";

/** What Kira keeps in its database. */
export const storage = {
  /** Bytes it takes on disk. */
  size: () => invoke<number>("database_size"),
  /** Empties the statistics page. Projects and sessions stay. */
  deleteStatistics: () => invoke<void>("delete_statistics"),
  /**
   * Deletes the projects, sessions and statistics, not the settings. Project folders are not
   * touched. Only pass `discardChanges` after the user confirmed it.
   */
  deleteAll: (removal: Removal) => invoke<void>("delete_all_data", { removal }),
};
