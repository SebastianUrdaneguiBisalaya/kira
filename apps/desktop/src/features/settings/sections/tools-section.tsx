import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import type { MessageKey } from "@kira/i18n";
import { git } from "@kira/ipc";
import type { GhState, Tools } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";

import { useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";

const ghStatuses: Record<GhState, MessageKey> = {
  missing: "onboarding.tools.missing",
  signedOut: "onboarding.tools.signedOut",
  signedIn: "onboarding.tools.signedIn",
};

/** Whether `git` and `gh` are installed and signed in. Kira only reads this; it changes nothing. */
export function ToolsSection() {
  const t = useText();
  // `null` while checking.
  const [tools, setTools] = useState<Tools | null>(null);
  const check = useCallback(async () => {
    setTools(null);
    setTools(await git.tools());
  }, []);

  useOnMount(check);

  const status = (ready: boolean, key: MessageKey) =>
    tools === null ? (
      <Badge variant="outline">{t("onboarding.checking")}</Badge>
    ) : (
      <Badge variant={ready ? "secondary" : "destructive"}>{t(key)}</Badge>
    );

  return (
    <SettingsSection title={t("settings.tools")}>
      <SettingRow title={t("onboarding.tools.git")} description={t("settings.tools.git.hint")}>
        {status(
          tools?.git ?? false,
          tools?.git ? "onboarding.tools.ready" : "onboarding.tools.missing",
        )}
      </SettingRow>
      <SettingRow
        title={t("onboarding.tools.gh")}
        description={
          tools?.gh === "signedOut" ? t("onboarding.tools.signIn") : t("settings.tools.gh.hint")
        }
      >
        {status(tools?.gh === "signedIn", ghStatuses[tools?.gh ?? "missing"])}
      </SettingRow>
      <SettingRow title={t("settings.tools.check")} description={t("settings.tools.check.hint")}>
        <Button
          variant="outline"
          size="sm"
          disabled={tools === null}
          onClick={() => {
            check().catch((error: unknown) => console.error(error));
          }}
        >
          {t("onboarding.checkAgain")}
        </Button>
      </SettingRow>
    </SettingsSection>
  );
}
