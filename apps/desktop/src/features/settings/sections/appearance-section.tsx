import { useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import { localeNames, locales } from "@kira/i18n";
import type { Locale } from "@kira/i18n";
import type { Theme } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

const themes: Theme[] = ["system", "dark", "light"];

/** Theme and language. */
export function AppearanceSection() {
  const t = useText();
  const theme = usePreferences((state) => state.saved?.theme ?? state.theme);
  const locale = usePreferences((state) => state.saved?.locale ?? null);

  const themeItems = useMemo(
    () => themes.map((value) => ({ value, label: t(`theme.${value}`) })),
    [t],
  );
  const localeItems = useMemo(
    () => [
      { value: null, label: t("settings.appearance.systemLanguage") },
      ...locales.map((value): { value: Locale | null; label: string } => ({
        value,
        label: localeNames[value],
      })),
    ],
    [t],
  );

  return (
    <SettingsSection title={t("settings.appearance")}>
      <SettingRow title={t("theme.label")} description={t("settings.appearance.theme.hint")}>
        <ChoiceSelect
          label={t("theme.label")}
          value={theme}
          items={themeItems}
          onChange={(value) => save({ theme: value })}
        />
      </SettingRow>
      <SettingRow title={t("language.label")} description={t("settings.appearance.language.hint")}>
        <ChoiceSelect
          label={t("language.label")}
          value={locale}
          items={localeItems}
          onChange={(value) => save({ locale: value })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
