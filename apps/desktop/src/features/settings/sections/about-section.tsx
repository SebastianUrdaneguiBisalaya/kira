import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { updates } from "@kira/ipc";

import { useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

/** The version running now. */
export function AboutSection() {
  const t = useText();
  const [version, setVersion] = useState<string | null>(null);

  useOnMount(async () => setVersion(await updates.current()));

  return (
    <SettingsSection title={t("settings.about")}>
      <SettingRow title={t("settings.about.version")}>
        <span className="font-mono text-sm text-muted-foreground">{version ?? "…"}</span>
      </SettingRow>
    </SettingsSection>
  );
}
