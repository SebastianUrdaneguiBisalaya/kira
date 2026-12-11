/** What Kira knows about updates: the version found, the download and the dialog that shows it. */
import { create } from "zustand";

import { updates } from "@kira/ipc";
import type { AvailableUpdate } from "@kira/ipc";

/** Why an install did not happen: sessions are working, or anything else. */
type InstallError = "busy" | "failed";

interface UpdatesState {
  /** A check is running, or the last one could not reach the server. */
  checking: boolean;
  checkFailed: boolean;
  /** Set once a check has answered; `null` means up to date. */
  checked: boolean;
  available: AvailableUpdate | null;
  /** Bytes downloaded and the total, once an install started. */
  progress: { downloaded: number; total: number | null } | null;
  installError: InstallError | null;
  open: boolean;
  setOpen: (open: boolean) => void;
  /** `announce` opens the dialog when an update exists: always from settings, once per launch at startup. */
  check: (announce: boolean) => Promise<void>;
  install: () => Promise<void>;
}

/** The startup announcement happens once per launch, even if the layout mounts again. */
let announced = false;

export const useUpdates = create<UpdatesState>()((set, get) => ({
  checking: false,
  checkFailed: false,
  checked: false,
  available: null,
  progress: null,
  installError: null,
  open: false,
  setOpen: (open) => set({ open }),
  check: async (announce) => {
    if (get().checking || get().progress) {
      return;
    }
    set({ checking: true, checkFailed: false });
    try {
      const available = await updates.check();
      set({ checking: false, checked: true, available });
      if (available && announce && !announced) {
        announced = true;
        set({ open: true });
      }
    } catch (error) {
      console.error(error);
      set({ checking: false, checkFailed: true });
    }
  },
  install: async () => {
    if (get().progress) {
      return;
    }
    set({ progress: { downloaded: 0, total: null }, installError: null });
    try {
      // Resolves only if the restart did not happen.
      await updates.install((progress) => set({ progress }));
    } catch (error) {
      const busy = (error as { code?: string } | null)?.code === "busy";
      set({ installError: busy ? "busy" : "failed" });
    }
    set({ progress: null });
  },
}));
