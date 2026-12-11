import { Switch } from "@kira/ui/components/switch";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

/** Whether Kira looks for new issues and pull requests. */
export function GitHubSection() {
  const t = useText();
  const check = usePreferences((state) => state.saved?.githubCheck ?? false);

  return (
    <SettingsSection title={t("settings.github")}>
      <SettingRow title={t("settings.github.check")} description={t("settings.github.check.hint")}>
        <Switch
          aria-label={t("settings.github.check")}
          checked={check}
          onCheckedChange={(on) => save({ githubCheck: on })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
