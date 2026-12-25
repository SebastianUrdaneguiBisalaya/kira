/** The dictation models: which are installed, and the download in progress. */
import { create } from "zustand";

import { voice } from "@kira/ipc";
import type { CommandError, DictationModel, ModelProgress, ModelStatus } from "@kira/ipc";

interface DictationModelsState {
  /** `null` until they are read. */
  models: ModelStatus[] | null;
  /** The model being downloaded, one at a time, and how much has arrived. */
  download: { model: DictationModel; progress: ModelProgress } | null;
  /** The last download or deletion that failed, in the words of the backend. */
  failed: { model: DictationModel; message: string } | null;
  refresh: () => Promise<void>;
  start: (model: DictationModel) => Promise<void>;
  cancel: () => Promise<void>;
  remove: (model: DictationModel) => Promise<void>;
}

const messageOf = (error: unknown) => (error as { message?: string } | null)?.message ?? "";

export const useDictationModels = create<DictationModelsState>()((set, get) => ({
  models: null,
  download: null,
  failed: null,

  refresh: async () => {
    try {
      set({ models: await voice.models() });
    } catch (error) {
      console.error(error);
    }
  },

  start: async (model) => {
    if (get().download !== null) {
      return;
    }
    set({ download: { model, progress: { downloaded: 0, total: 0 } }, failed: null });
    try {
      await voice.downloadModel(model, (progress) => set({ download: { model, progress } }));
    } catch (error) {
      // Cancelling is the user's choice, not a failure.
      if ((error as CommandError | null)?.code !== "cancelled") {
        console.error(error);
        set({ failed: { model, message: messageOf(error) } });
      }
    } finally {
      set({ download: null });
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

  remove: async (model) => {
    set({ failed: null });
    try {
      await voice.deleteModel(model);
    } catch (error) {
      console.error(error);
      set({ failed: { model, message: messageOf(error) } });
    }
    await get().refresh();
  },
}));
