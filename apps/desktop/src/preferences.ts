/** The user's preferences, and the interface's reaction to them. */
import { create } from "zustand";

import { detectLocale, translate } from "@kira/i18n";
import type { Locale, MessageKey } from "@kira/i18n";
import { appWindow, settings } from "@kira/ipc";
import type { MenuLabels, Settings, Theme } from "@kira/ipc";

interface Preferences {
  theme: Theme;
  locale: Locale;
  /** What is saved; `null` until it has been read. */
  saved: Settings | null;
  load: () => Promise<void>;
  change: (changes: Partial<Pick<Settings, "theme" | "locale">>) => Promise<void>;
}

const systemLocale = detectLocale(navigator.languages);

function menuLabels(locale: Locale): MenuLabels {
  const t = (key: MessageKey) => translate(locale, key);
  return {
    about: t("menu.about"),
    hide: t("menu.hide"),
    hideOthers: t("menu.hideOthers"),
    showAll: t("menu.showAll"),
    quit: t("menu.quit"),
    edit: t("menu.edit"),
    undo: t("menu.undo"),
    redo: t("menu.redo"),
    cut: t("menu.cut"),
    copy: t("menu.copy"),
    paste: t("menu.paste"),
    selectAll: t("menu.selectAll"),
    window: t("menu.window"),
    minimize: t("menu.minimize"),
    zoom: t("menu.zoom"),
    fullScreen: t("menu.fullScreen"),
    closeWindow: t("menu.closeWindow"),
  };
}

/** Makes the page, the window and the menu match. */
function apply(theme: Theme, locale: Locale) {
  const root = document.documentElement;
  root.classList.toggle("dark", theme === "dark");
  root.style.colorScheme = theme;
  root.lang = locale;
  Promise.all([appWindow.setTheme(theme), appWindow.setMenuLabels(menuLabels(locale))]).catch(
    (error: unknown) => console.error(error),
  );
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
