import { useMemo, useState } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { Choice } from "#components/choice-select";
import type { ModelGroup } from "#components/model-groups";
import { useOnMount } from "#hooks/use-on-mount";
import { findModel } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import { sessions } from "@kira/ipc";
import type { AgentCli, Effort, PermissionMode, ProviderInfo } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { ModelPicker } from "../model-picker";
import { SettingRow, SettingsSection } from "../setting-row";

const permissionModes: PermissionMode[] = ["ask", "acceptEdits", "plan"];

/** What new sessions start with: the model, the permission mode and the effort. */
export function SessionsSection() {
  const t = useText();
  const provider = usePreferences((state) => state.saved?.sessionProvider ?? null);
  const model = usePreferences((state) => state.saved?.sessionModel ?? null);
  const mode = usePreferences((state) => state.saved?.sessionPermissionMode ?? "ask");
  const effort = usePreferences((state) => state.saved?.sessionEffort ?? null);
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [agents, setAgents] = useState<AgentCli[]>([]);

  useOnMount(async () => {
    const [foundProviders, foundAgents] = await Promise.all([
      sessions.providers(),
      sessions.agentClis(),
    ]);
    setProviders(foundProviders);
    setAgents(foundAgents);
  });

  // Models only of the supported agents that are installed, one group per agent.
  const modelGroups = useMemo(
    (): ModelGroup[] =>
      providers
        .filter((info) =>
          agents.some((agent) => agent.id === info.id && agent.supported && agent.installed),
        )
        .map((info) => ({
          id: info.id,
          name: agents.find((agent) => agent.id === info.id)?.name ?? info.id,
          models: info.models,
        })),
    [providers, agents],
  );
  const choice = useMemo(
    (): ModelChoice | null => (provider && model ? { provider, model } : null),
    [provider, model],
  );
  const modeItems = useMemo(
    () => permissionModes.map((value) => ({ value, label: t(`permissionMode.${value}`) })),
    [t],
  );
  const efforts = findModel(providers, choice)?.efforts;
  const effortItems = useMemo(
    (): Choice<Effort | null>[] => [
      { value: null, label: t("chat.effort.default") },
      ...(efforts ?? []).map((value) => ({ value, label: t(`chat.effort.${value}`) })),
    ],
    [efforts, t],
  );

  const chooseModel = (next: ModelChoice) => {
    const found = findModel(providers, next);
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
            onChange={(value) => save({ sessionEffort: value })}
          />
        </SettingRow>
      )}
    </SettingsSection>
  );
}
