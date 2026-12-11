import { localeNames, locales } from "@kira/i18n";
import type { Theme } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { usePreferences, useText } from "./store";

const themes: Theme[] = ["system", "dark", "light"];

/** Switches the theme and the language. */
export function AppearanceControls() {
  const t = useText();
  const { theme, locale, saved, change } = usePreferences();
  const save = (changes: Parameters<typeof change>[0]) => {
    change(changes).catch((error: unknown) => console.error(error));
  };

  return (
    <div className="flex gap-6">
      <fieldset aria-label={t("theme.label")} className="flex gap-1">
        {themes.map((option) => (
          <Button
            key={option}
            size="sm"
            variant={option === theme ? "secondary" : "ghost"}
            aria-pressed={option === theme}
            disabled={!saved}
            onClick={() => save({ theme: option })}
          >
            {t(`theme.${option}`)}
          </Button>
        ))}
      </fieldset>
      <fieldset aria-label={t("language.label")} className="flex gap-1">
        {locales.map((option) => (
          <Button
            key={option}
            size="sm"
            variant={option === locale ? "secondary" : "ghost"}
            aria-pressed={option === locale}
            disabled={!saved}
            lang={option}
            onClick={() => save({ locale: option })}
          >
            {localeNames[option]}
          </Button>
        ))}
      </fieldset>
    </div>
  );
}
