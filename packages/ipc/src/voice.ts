import { Channel, invoke } from "@tauri-apps/api/core";

import type { DictationEvent, DictationLanguage, ModelProgress, ModelStatus } from "./bindings";

/** Dictation, transcribed on this computer. */
export const voice = {
  modelStatus: () => invoke<ModelStatus>("voice_model_status"),
  /** Rejects with `cancelled` if `cancelDownload` is called. */
  downloadModel: (onProgress: (progress: ModelProgress) => void) => {
    const progress = new Channel<ModelProgress>();
    progress.onmessage = onProgress;
    return invoke<void>("download_voice_model", { progress });
  },
  cancelDownload: () => invoke<void>("cancel_voice_download"),
  deleteModel: () => invoke<void>("delete_voice_model"),
  /** Rejects with `notFound` without the model, or `microphone`. */
  start: (language: DictationLanguage, onEvent: (event: DictationEvent) => void) => {
    const events = new Channel<DictationEvent>();
    events.onmessage = onEvent;
    return invoke<void>("start_dictation", { language, events });
  },
  /** Releases the microphone; the last phrases still arrive, then `finished`. */
  stop: () => invoke<void>("stop_dictation"),
};
