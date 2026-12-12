import { useCallback, useEffect, useRef, useState } from "react";

import { voice } from "@kira/ipc";
import type { CommandError } from "@kira/ipc";

import { usePreferences } from "../preferences/store";

/** Why dictation could not start or stopped. */
export type DictationProblem = "missingModel" | "microphone" | "failed";

/**
 * Starts and stops dictation in the language from settings, read at each start so a change applies
 * to the next one. `onPhrase` gets each phrase as it is transcribed. The audio never leaves the
 * machine and is not stored.
 */
export function useDictation(onPhrase: (text: string) => void) {
  const language = usePreferences((state) => state.saved?.dictationLanguage ?? "english");
  const [listening, setListening] = useState(false);
  const [problem, setProblem] = useState<DictationProblem | null>(null);
  // Read when a phrase arrives, so a new callback never restarts the dictation.
  const phrase = useRef(onPhrase);
  const active = useRef(false);
  useEffect(() => {
    phrase.current = onPhrase;
  }, [onPhrase]);
  useEffect(() => {
    active.current = listening;
  }, [listening]);

  // Leaving the composer releases the microphone.
  useEffect(
    () => () => {
      if (active.current) {
        voice.stop().catch((error: unknown) => console.error(error));
      }
    },
    [],
  );

  const start = useCallback(async () => {
    setProblem(null);
    setListening(true);
    try {
      await voice.start(language, (event) => {
        if (event.type === "phrase") {
          phrase.current(event.text);
        } else if (event.type === "failed") {
          console.error(event.message);
          setProblem("failed");
          setListening(false);
        } else {
          setListening(false);
        }
      });
    } catch (error) {
      console.error(error);
      const code = (error as CommandError | null)?.code;
      setProblem(
        code === "notFound" ? "missingModel" : code === "microphone" ? "microphone" : "failed",
      );
      setListening(false);
    }
  }, [language]);

  /** Releases the microphone; the last phrases still arrive, then listening ends. */
  const stop = useCallback(async () => {
    try {
      await voice.stop();
    } catch (error) {
      console.error(error);
      setListening(false);
    }
  }, []);

  /** Hides the problem. */
  const dismiss = useCallback(() => setProblem(null), []);

  const toggle = useCallback(() => void (active.current ? stop() : start()), [start, stop]);
  return { listening, problem, toggle, stop, dismiss };
}
