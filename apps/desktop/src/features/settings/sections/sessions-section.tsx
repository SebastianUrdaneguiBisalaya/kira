import { useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { Choice } from "#components/choice-select";
import type { ModelGroup } from "#components/model-groups";
import { defaultChoice, findModel } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import type { Effort, PermissionMode } from "@kira/ipc";
import { Switch } from "@kira/ui/components/switch";

import { useEnabledProviders } from "../../agents/store";
import { save, usePreferences, useText } from "../../preferences/store";
import { ModelPicker } from "../model-picker";
import { SettingRow, SettingsSection } from "../setting-row";

const permissionModes: PermissionMode[] = ["ask", "acceptEdits", "plan"];

/** What new sessions start with: the model, the permission mode, the effort and how they get their title. */
export function SessionsSection() {
  const t = useText();
  const saved = usePreferences((state) => state.saved);
  const titles = saved?.generateTitles ?? true;
  const mode = saved?.sessionPermissionMode ?? "ask";
  const enabled = useEnabledProviders();

  // One group per agent.
  const modelGroups = useMemo(
    (): ModelGroup[] =>
      (enabled?.providers ?? []).map((info) => ({
        id: info.id,
        name: enabled?.names[info.id] ?? info.id,
        models: info.models,
      })),
    [enabled],
  );
  const choice = useMemo(() => defaultChoice(saved, enabled?.providers ?? null), [saved, enabled]);
  const modeItems = useMemo(
    () => permissionModes.map((value) => ({ value, label: t(`permissionMode.${value}`) })),
    [t],
  );
  const efforts = findModel(enabled?.providers ?? [], choice)?.efforts;
  // The saved effort is for the saved model, which may not be the one shown.
  const effort =
    saved?.sessionEffort && choice?.provider === saved.sessionProvider ? saved.sessionEffort : null;
  const effortItems = useMemo(
    (): Choice<Effort | null>[] => [
      { value: null, label: t("chat.effort.default") },
      ...(efforts ?? []).map((value) => ({ value, label: t(`chat.effort.${value}`) })),
    ],
    [efforts, t],
  );

  const chooseModel = (next: ModelChoice) => {
    const found = findModel(enabled?.providers ?? [], next);
    if (!found) {
      return;
    }
    // Effort levels belong to a model: keep the saved one only if the new model has it.
    const keeps = effort !== null && found.efforts.includes(effort);
    save({
      sessionProvider: next.provider,
      sessionModel: next.model,
      sessionEffort: keeps ? effort : null,
    });
  };

  return (
    <SettingsSection title={t("settings.sessions")}>
      <SettingRow title={t("onboarding.model")} description={t("settings.sessions.model.hint")}>
        <ModelPicker
          label={t("onboarding.model")}
          groups={modelGroups}
          choice={choice}
          disabled={modelGroups.length === 0}
          onChoice={chooseModel}
        />
      </SettingRow>
      <SettingRow
        title={t("onboarding.permissionMode")}
        description={t("settings.sessions.permissionMode.hint")}
      >
        <ChoiceSelect
          label={t("onboarding.permissionMode")}
          value={mode}
          items={modeItems}
          onChange={(value) => save({ sessionPermissionMode: value })}
        />
      </SettingRow>
      {efforts && efforts.length > 0 && (
        <SettingRow
          title={t("settings.sessions.effort")}
          description={t("settings.sessions.effort.hint")}
        >
          <ChoiceSelect
            label={t("settings.sessions.effort")}
            value={effort}
            items={effortItems}
            onChange={(value) =>
              save({
                sessionProvider: choice?.provider,
                sessionModel: choice?.model,
                sessionEffort: value,
              })
            }
          />
        </SettingRow>
      )}
      <SettingRow
        title={t("settings.sessions.titles")}
        description={t("settings.sessions.titles.hint")}
      >
        <Switch
          aria-label={t("settings.sessions.titles")}
          checked={titles}
          onCheckedChange={(on) => save({ generateTitles: on })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
