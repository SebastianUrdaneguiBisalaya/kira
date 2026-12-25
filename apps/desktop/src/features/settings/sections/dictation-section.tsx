import { useText } from "../../preferences/store";
import { SettingsSection } from "../setting-row";
import { DictationModelRow } from "./dictation-model-row";

/** The dictation model. It detects the language, so there is none to choose. */
export function DictationSection() {
  const t = useText();

  return (
    <SettingsSection title={t("settings.dictation")}>
      <DictationModelRow />
    </SettingsSection>
  );
}
