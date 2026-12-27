import { invoke } from "@tauri-apps/api/core";

import type { Activity, Statistics, StatisticsRange } from "./bindings";

/** How the agents were used, in every project and also in deleted sessions. */
export const statistics = {
  of: (range: StatisticsRange) => invoke<Statistics>("statistics", { range }),
  /** The turns of each day of the last year and the current streak. */
  activity: () => invoke<Activity>("activity"),
};
