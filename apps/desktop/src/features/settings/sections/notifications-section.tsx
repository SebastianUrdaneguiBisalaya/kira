import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { notifications } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Switch } from "@kira/ui/components/switch";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

/** Whether Kira notifies, and whether the system lets it. */
export function NotificationsSection() {
  const t = useText();
  const wanted = usePreferences((state) => state.saved?.notifications ?? false);
  // `null` while asking the system.
  const [allowed, setAllowed] = useState<boolean | null>(null);

  useOnMount(async () => setAllowed(await notifications.isAllowed()));

  const toggle = async (on: boolean) => {
    if (on && !allowed) {
      const granted = await notifications.requestPermission();
      setAllowed(granted);
      if (!granted) {
        return;
      }
    }
    save({ notifications: on });
  };

  return (
    <SettingsSection title={t("settings.notifications")}>
      <SettingRow
        title={t("settings.notifications.sessions")}
        description={t("onboarding.notifications.hint")}
      >
        <Switch
          aria-label={t("settings.notifications.sessions")}
          checked={wanted && allowed === true}
          disabled={allowed === null}
          onCheckedChange={(on) => {
            toggle(on).catch((error: unknown) => console.error(error));
          }}
        />
      </SettingRow>
      {allowed === false && (
        <SettingRow
          title={t("settings.notifications.blocked")}
          description={t("settings.notifications.blocked.hint")}
        >
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              notifications.openSystemSettings().catch((error: unknown) => console.error(error));
            }}
          >
            {t("onboarding.notifications.openSettings")}
          </Button>
        </SettingRow>
      )}
    </SettingsSection>
  );
}
