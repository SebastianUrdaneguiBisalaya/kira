import { Channel, invoke } from "@tauri-apps/api/core";

import type { DictationEvent, DictationModel, ModelProgress, ModelStatus } from "./bindings";

/** Dictation, transcribed on this computer. */
export const voice = {
  models: () => invoke<ModelStatus[]>("voice_models"),
  /** Rejects with `cancelled` if `cancelDownload` is called. */
  downloadModel: (model: DictationModel, onProgress: (progress: ModelProgress) => void) => {
    const progress = new Channel<ModelProgress>();
    progress.onmessage = onProgress;
    return invoke<void>("download_voice_model", { model, progress });
  },
  cancelDownload: () => invoke<void>("cancel_voice_download"),
  /** Rejects with `busy` while a model downloads. */
  deleteModel: (model: DictationModel) => invoke<void>("delete_voice_model", { model }),
  /** Uses the saved model and language. Rejects with `notFound` without the model, or `microphone`. */
  start: (onEvent: (event: DictationEvent) => void) => {
    const events = new Channel<DictationEvent>();
    events.onmessage = onEvent;
    return invoke<void>("start_dictation", { events });
  },
  /** Releases the microphone; the last phrases still arrive, then `finished`. */
  stop: () => invoke<void>("stop_dictation"),
};
