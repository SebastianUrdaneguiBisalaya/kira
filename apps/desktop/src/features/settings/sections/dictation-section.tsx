import { useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { DictationLanguage } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";
import { DictationModelRow } from "./dictation-model-row";

const languages: DictationLanguage[] = ["english", "spanish", "auto"];

/** The dictation model and the language it listens for. */
export function DictationSection() {
  const t = useText();
  const language = usePreferences((state) => state.saved?.dictationLanguage ?? "english");

  const items = useMemo(
    () => languages.map((value) => ({ value, label: t(`settings.dictation.language.${value}`) })),
    [t],
  );

  return (
    <SettingsSection title={t("settings.dictation")}>
      <DictationModelRow />
      <SettingRow
        title={t("settings.dictation.language")}
        description={t("settings.dictation.language.hint")}
      >
        <ChoiceSelect
          label={t("settings.dictation.language")}
          value={language}
          items={items}
          onChange={(value) => save({ dictationLanguage: value })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
