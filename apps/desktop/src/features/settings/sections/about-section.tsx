import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { updates } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useText } from "../../preferences/store";
import { useUpdates } from "../../updates/store";
import { SettingRow, SettingsSection } from "../setting-row";

/** The version running now and the check for a new one. */
export function AboutSection() {
  const t = useText();
  const [version, setVersion] = useState<string | null>(null);
  const checking = useUpdates((state) => state.checking);
  const checkFailed = useUpdates((state) => state.checkFailed);
  const checked = useUpdates((state) => state.checked);
  const available = useUpdates((state) => state.available);
  const check = useUpdates((state) => state.check);
  const setOpen = useUpdates((state) => state.setOpen);

  useOnMount(async () => setVersion(await updates.current()));

  const onClick = useCallback(() => {
    if (available) {
      setOpen(true);
    } else {
      void check(true);
    }
  }, [available, check, setOpen]);

  let status = t("settings.about.updates.hint");
  if (checking) {
    status = t("settings.about.updates.checking");
  } else if (checkFailed) {
    status = t("settings.about.updates.failed");
  } else if (available) {
    status = t("settings.about.updates.available", { version: available.version });
  } else if (checked) {
    status = t("settings.about.updates.upToDate");
  }

  return (
    <SettingsSection title={t("settings.about")}>
      <SettingRow title={t("settings.about.version")}>
        <span className="font-mono text-sm text-muted-foreground">{version ?? "…"}</span>
      </SettingRow>
      <SettingRow title={t("settings.about.updates")} description={status}>
        <Button variant="outline" disabled={checking} onClick={onClick}>
          {t(available ? "settings.about.updates.view" : "settings.about.updates.check")}
        </Button>
      </SettingRow>
    </SettingsSection>
  );
}
