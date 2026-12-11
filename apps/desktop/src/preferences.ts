/** The user's preferences, and the interface's reaction to them. */
import { create } from "zustand";

import { detectLocale, translate } from "@kira/i18n";
import type { Locale, MessageKey } from "@kira/i18n";
import { appWindow, settings } from "@kira/ipc";
import type { Settings, Theme } from "@kira/ipc";

interface Preferences {
  theme: Theme;
  locale: Locale;
  /** What is saved; `null` until it has been read. */
  saved: Settings | null;
  load: () => Promise<void>;
  change: (changes: Partial<Pick<Settings, "theme" | "locale">>) => Promise<void>;
}

const systemLocale = detectLocale(navigator.languages);

/** Makes the page and the window match. */
function apply(theme: Theme, locale: Locale) {
  const root = document.documentElement;
  root.classList.toggle("dark", theme === "dark");
  root.style.colorScheme = theme;
  root.lang = locale;
  appWindow.setTheme(theme).catch((error: unknown) => console.error(error));
}

export const usePreferences = create<Preferences>()((set, get) => {
  const show = (saved: Settings) => {
    const locale = saved.locale ?? systemLocale;
    set({ saved, theme: saved.theme, locale });
    apply(saved.theme, locale);
  };

  return {
    theme: "dark",
    locale: systemLocale,
    saved: null,
    load: async () => show(await settings.get()),
    change: async (changes) => {
      const current = get().saved;
      // Saving before reading would overwrite the other preferences.
      if (!current) {
        return;
      }
      const next = { ...current, ...changes };
      show(next);
      await settings.save(next);
    },
  };
});

/** A text in the current language, for code outside components. */
export function text(key: MessageKey, values?: Record<string, string | number>) {
  return translate(usePreferences.getState().locale, key, values);
}

/** Like `text`, and re-renders when the language changes. */
export function useText() {
  const locale = usePreferences((state) => state.locale);
  return (key: MessageKey, values?: Record<string, string | number>) =>
    translate(locale, key, values);
}
