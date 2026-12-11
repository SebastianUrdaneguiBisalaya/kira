import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke } from "@tauri-apps/api/core";

import type { AvailableUpdate, DownloadProgress } from "./bindings";

/** New versions of Kira. */
export const updates = {
  /** The version running now. */
  current: () => getVersion(),
  /** Resolves to `null` when Kira is up to date. */
  check: () => invoke<AvailableUpdate | null>("check_for_update"),
  /** Installs the version found by `check` and restarts. Rejects while sessions work. */
  install: (onProgress: (progress: DownloadProgress) => void) => {
    const progress = new Channel<DownloadProgress>();
    progress.onmessage = onProgress;
    return invoke<void>("install_update", { progress });
  },
};
