import { useEffect, useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { DictationLanguage } from "@kira/ipc";

import { useDictationModels } from "../../dictation/store";
import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";
import { DictationModelRow } from "./dictation-model-row";

const languages: DictationLanguage[] = ["english", "spanish", "auto"];

/** The model dictation uses, the language if that model lets it be chosen, and the downloads. */
export function DictationSection() {
  const t = useText();
  const models = useDictationModels((state) => state.models);
  const refresh = useDictationModels((state) => state.refresh);
  const model = usePreferences((state) => state.saved?.dictationModel ?? "parakeet");
  const language = usePreferences((state) => state.saved?.dictationLanguage ?? "english");

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const modelItems = useMemo(
    () =>
      (models ?? []).map((status) => ({
        value: status.model,
        label: t(`settings.dictation.model.${status.model}`),
      })),
    [models, t],
  );
  const languageItems = useMemo(
    () => languages.map((value) => ({ value, label: t(`settings.dictation.language.${value}`) })),
    [t],
  );
  const chosen = models?.find((status) => status.model === model);

  return (
    <SettingsSection title={t("settings.dictation")}>
      <SettingRow
        title={t("settings.dictation.model")}
        description={
          chosen && !chosen.installed
            ? t("settings.dictation.model.missing")
            : t("settings.dictation.model.hint")
        }
      >
        <ChoiceSelect
          label={t("settings.dictation.model")}
          value={model}
          items={modelItems}
          onChange={(value) => save({ dictationModel: value })}
        />
      </SettingRow>
      {chosen?.choosesLanguage && (
        <SettingRow
          title={t("settings.dictation.language")}
          description={t("settings.dictation.language.hint")}
        >
          <ChoiceSelect
            label={t("settings.dictation.language")}
            value={language}
            items={languageItems}
            onChange={(value) => save({ dictationLanguage: value })}
          />
        </SettingRow>
      )}
      {models?.map((status) => (
        <DictationModelRow key={status.model} status={status} />
      ))}
    </SettingsSection>
  );
}
