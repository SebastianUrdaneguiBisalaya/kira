/** The user's preferences, and the interface's reaction to them. */
import { useCallback } from "react";
import { create } from "zustand";

import { detectLocale, translate } from "@kira/i18n";
import type { Locale, MessageKey } from "@kira/i18n";
import { appWindow, settings } from "@kira/ipc";
import type { MenuLabels, Settings, Theme } from "@kira/ipc";

import { paintTintStrength } from "./paint-tint-strength";

interface Preferences {
  theme: Theme;
  locale: Locale;
  /** What is saved; `null` until it has been read. */
  saved: Settings | null;
  load: () => Promise<void>;
  change: (changes: Partial<Settings>) => Promise<void>;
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

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

/** Paints the page in the theme, resolving `system` to what the OS uses now. */
function paint(theme: Theme) {
  const resolved = theme === "system" ? (systemDark.matches ? "dark" : "light") : theme;
  const root = document.documentElement;
  root.classList.toggle("dark", resolved === "dark");
  root.style.colorScheme = resolved;
}

/** Sets the color, the fonts, the text size and the heatmap palette; the theme tokens follow the attributes. */
function paintLook(saved: Settings) {
  const { dataset } = document.documentElement;
  dataset.interfaceFont = saved.interfaceFont;
  dataset.codeFont = saved.codeFont;
  dataset.headingFont = saved.headingFont;
  dataset.fontSize = saved.fontSize;
  dataset.heatmap = saved.heatmapPalette;
  dataset.tint = saved.tint;
  paintTintStrength(saved.tintStrength);
}

/** Makes the page, the window and the menu match. */
function apply(theme: Theme, locale: Locale) {
  paint(theme);
  document.documentElement.lang = locale;
  Promise.all([appWindow.setTheme(theme), appWindow.setMenuLabels(menuLabels(locale))]).catch(
    (error: unknown) => console.error(error),
  );
}

export const usePreferences = create<Preferences>()((set, get) => {
  // The window follows the OS by itself; the page has to be repainted.
  systemDark.addEventListener("change", () => {
    if (get().theme === "system") {
      paint("system");
    }
  });

  const show = (saved: Settings) => {
    const locale = saved.locale ?? systemLocale;
    set({ saved, theme: saved.theme, locale });
    paintLook(saved);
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

/**
 * Like `text`, and re-renders when the language changes. The function only changes with the
 * language, so memoized values and effects that use it do not run again on every render.
 */
export function useText() {
  const locale = usePreferences((state) => state.locale);
  return useCallback(
    (key: MessageKey, values?: Record<string, string | number>) => translate(locale, key, values),
    [locale],
  );
}

/** Saves a change of preferences, logging a failure. Stable, for the controls that call it. */
export function save(changes: Partial<Settings>) {
  usePreferences
    .getState()
    .change(changes)
    .catch((error: unknown) => console.error(error));
}
