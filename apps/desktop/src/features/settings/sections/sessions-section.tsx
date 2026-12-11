import { useMemo, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { sessions } from "@kira/ipc";
import type { AgentCli, Effort, PermissionMode, ProviderInfo } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { ChoiceSelect } from "../choice-select";
import type { Choice } from "../choice-select";
import { SettingRow, SettingsSection } from "../setting-row";

const permissionModes: PermissionMode[] = ["ask", "acceptEdits", "plan"];

/** One select value for a provider's model. Ids never contain a newline. */
const modelKey = (provider: string, model: string) => `${provider}\n${model}`;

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
    () =>
      providers
        .filter((info) =>
          agents.some((agent) => agent.id === info.id && agent.supported && agent.installed),
        )
        .map((info) => ({
          id: info.id,
          label: agents.find((agent) => agent.id === info.id)?.name ?? info.id,
          items: info.models.map((item) => ({
            value: modelKey(info.id, item.id) as string | null,
            label: item.name,
          })),
        })),
    [providers, agents],
  );
  const modelItems = useMemo(() => modelGroups.flatMap((group) => group.items), [modelGroups]);
  const modeItems = useMemo(
    () => permissionModes.map((value) => ({ value, label: t(`permissionMode.${value}`) })),
    [t],
  );
  const efforts = providers.find((info) => info.id === provider)?.capabilities.efforts;
  const effortItems = useMemo(
    (): Choice<Effort | null>[] => [
      { value: null, label: t("chat.effort.default") },
      ...(efforts ?? []).map((value) => ({ value, label: t(`chat.effort.${value}`) })),
    ],
    [efforts, t],
  );

  const chooseModel = (value: string | null) => {
    const [nextProvider, nextModel] = value?.split("\n") ?? [];
    const found = providers.find((info) => info.id === nextProvider);
    if (!found || !nextModel) {
      return;
    }
    // Effort levels belong to a provider: keep the saved one only if the new provider has it.
    const keeps = effort !== null && found.capabilities.efforts.includes(effort);
    save({
      sessionProvider: found.id,
      sessionModel: nextModel,
      sessionEffort: keeps ? effort : null,
    });
  };

  return (
    <SettingsSection title={t("settings.sessions")}>
      <SettingRow title={t("onboarding.model")} description={t("settings.sessions.model.hint")}>
        <ChoiceSelect
          label={t("onboarding.model")}
          value={provider && model ? modelKey(provider, model) : null}
          items={modelItems}
          groups={modelGroups}
          disabled={modelItems.length === 0}
          onChange={chooseModel}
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
