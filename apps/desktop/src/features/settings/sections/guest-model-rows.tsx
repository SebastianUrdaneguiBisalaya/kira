import { useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import type { Choice } from "#components/choice-select";
import { changeGuest, findModel, guestChoice } from "#lib/models";
import type { AgentModel, Effort, ProviderInfo } from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { ModelPicker } from "../model-picker";
import { SettingRow } from "../setting-row";

/** The model and the effort an agent uses when it helps in another agent's session. */
export function GuestModelRows({ provider, name }: { provider: ProviderInfo; name: string }) {
  const t = useText();
  const saved = usePreferences((state) => state.saved);
  const choice = useMemo(() => guestChoice(saved, provider, undefined), [saved, provider]);
  const groups = useMemo(
    () => [{ id: provider.id, name, models: provider.models }],
    [provider, name],
  );
  const efforts = findModel([provider], choice)?.efforts;
  const effortItems = useMemo(
    (): Choice<Effort | null>[] => [
      { value: null, label: t("chat.effort.default") },
      ...(efforts ?? []).map((value) => ({ value, label: t(`chat.effort.${value}`) })),
    ],
    [efforts, t],
  );

  const change = (next: Partial<AgentModel>) => {
    if (choice) {
      const { model, effort } = changeGuest([provider], choice, next);
      save({ agentModels: { ...saved?.agentModels, [provider.id]: { model, effort } } });
    }
  };

  const modelLabel = t("settings.agents.model", { agent: name });
  const effortLabel = t("settings.agents.effort", { agent: name });
  return (
    <>
      <SettingRow title={modelLabel} description={t("settings.agents.model.hint", { agent: name })}>
        <ModelPicker
          label={modelLabel}
          groups={groups}
          choice={choice}
          disabled={!choice}
          onChoice={({ model }) => change({ model })}
        />
      </SettingRow>
      {choice && efforts && efforts.length > 0 && (
        <SettingRow title={effortLabel} description={t("settings.sessions.effort.hint")}>
          <ChoiceSelect
            label={effortLabel}
            value={choice.effort}
            items={effortItems}
            onChange={(effort) => change({ effort })}
          />
        </SettingRow>
      )}
    </>
  );
}
