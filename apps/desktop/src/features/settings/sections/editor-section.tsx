import { useMemo, useState } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { Choice } from "#components/choice-select";
import { useOnMount } from "#hooks/use-on-mount";
import { editors } from "@kira/ipc";
import type { Editor } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

/** The editor projects open in. */
export function EditorSection() {
  const t = useText();
  const editor = usePreferences((state) => state.saved?.editor ?? null);
  const [installed, setInstalled] = useState<Editor[]>([]);

  useOnMount(async () => setInstalled(await editors.list()));

  const items = useMemo(
    (): Choice<string | null>[] => [
      { value: null, label: t("onboarding.editor.none") },
      ...installed.map((item) => ({ value: item.id, label: item.name })),
    ],
    [installed, t],
  );

  return (
    <SettingsSection title={t("settings.editor")}>
      <SettingRow title={t("onboarding.editor")} description={t("settings.editor.hint")}>
        <ChoiceSelect
          label={t("onboarding.editor")}
          value={editor}
          items={items}
          onChange={(value) => save({ editor: value })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
