/** The dictation model: whether it is installed, and its download. Shared by settings and the composer. */
import { create } from "zustand";

import { voice } from "@kira/ipc";
import type { CommandError, ModelProgress, ModelStatus } from "@kira/ipc";

interface DictationModelState {
  /** `null` until it is read. */
  status: ModelStatus | null;
  /** Set while the model downloads. */
  progress: ModelProgress | null;
  /** The last download or deletion that failed, in the words of the backend. */
  failed: string | null;
  refresh: () => Promise<void>;
  download: () => Promise<void>;
  cancel: () => Promise<void>;
  remove: () => Promise<void>;
}

const messageOf = (error: unknown) => (error as { message?: string } | null)?.message ?? "";

export const useDictationModel = create<DictationModelState>()((set, get) => ({
  status: null,
  progress: null,
  failed: null,

  refresh: async () => {
    try {
      set({ status: await voice.modelStatus() });
    } catch (error) {
      console.error(error);
    }
  },

  download: async () => {
    const { status, progress } = get();
    if (progress !== null) {
      return;
    }
    set({ progress: { downloaded: 0, total: status?.size ?? 0 }, failed: null });
    try {
      await voice.downloadModel((next) => set({ progress: next }));
    } catch (error) {
      // Cancelling is the user's choice, not a failure.
      if ((error as CommandError | null)?.code !== "cancelled") {
        console.error(error);
        set({ failed: messageOf(error) });
      }
    } finally {
      set({ progress: null });
      await get().refresh();
    }
  },

  cancel: async () => {
    try {
      await voice.cancelDownload();
    } catch (error) {
      console.error(error);
    }
  },

  remove: async () => {
    set({ failed: null });
    try {
      await voice.deleteModel();
    } catch (error) {
      console.error(error);
      set({ failed: messageOf(error) });
    }
    await get().refresh();
  },
}));
