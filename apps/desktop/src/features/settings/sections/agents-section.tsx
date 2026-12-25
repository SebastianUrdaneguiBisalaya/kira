import { useOnMount } from "#hooks/use-on-mount";
import { guestChoice } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import type { ProviderId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Switch } from "@kira/ui/components/switch";

import { AgentChip } from "../../agents/agent-chip";
import { detectAgents, useAgents, useEnabledProviders } from "../../agents/store";
import { save, usePreferences, useText } from "../../preferences/store";
import { ModelPicker } from "../model-picker";
import { SettingRow, SettingsSection } from "../setting-row";

const nobody: ProviderId[] = [];

/**
 * The agents of this computer, as in onboarding, which ones new sessions can use, and the model each
 * one uses as a guest.
 */
export function AgentsSection() {
  const t = useText();
  const agents = useAgents((state) => state.agents);
  const looking = useAgents((state) => state.looking);
  const usable = useEnabledProviders();
  const enabled = usable?.providers;
  const saved = usePreferences((state) => state.saved);
  const disabled = usePreferences((state) => state.saved?.disabledAgents ?? nobody);

  // One installed while Kira was open shows up by opening this section.
  useOnMount(detectAgents);

  const toggle = (id: ProviderId, on: boolean) => {
    const others = disabled.filter((other) => other !== id);
    save({ disabledAgents: on ? others : [...others, id] });
  };

  const chooseModel = ({ provider, model }: ModelChoice) =>
    save({ agentModels: { ...saved?.agentModels, [provider]: model } });

  return (
    <SettingsSection title={t("settings.agents")}>
      <p className="text-xs text-muted-foreground">{t("settings.agents.hint")}</p>
      <ul className="flex flex-wrap gap-2 py-3.5">
        {agents?.map((agent) => {
          const on = !disabled.includes(agent.id);
          // Without any agent Kira could not start a session.
          const last = enabled?.length === 1 && enabled[0]?.id === agent.id;
          return (
            <AgentChip key={agent.id} agent={agent}>
              {agent.supported && agent.installed && (
                <Switch
                  size="sm"
                  aria-label={t("settings.agents.use", { agent: agent.name })}
                  checked={on}
                  disabled={on && last}
                  onCheckedChange={(next) => toggle(agent.id, next)}
                />
              )}
            </AgentChip>
          );
        })}
      </ul>
      {usable &&
        usable.providers.map((provider) => {
          const name = usable.names[provider.id] ?? provider.id;
          const label = t("settings.agents.model", { agent: name });
          return (
            <SettingRow
              key={provider.id}
              title={label}
              description={t("settings.agents.model.hint", { agent: name })}
            >
              <ModelPicker
                label={label}
                groups={[{ id: provider.id, name, models: provider.models }]}
                choice={guestChoice(saved, provider, undefined)}
                disabled={provider.models.length === 0}
                onChoice={chooseModel}
              />
            </SettingRow>
          );
        })}
      <SettingRow title={t("onboarding.checkAgain")} description={t("settings.agents.check.hint")}>
        <Button
          variant="outline"
          size="sm"
          disabled={looking}
          onClick={() => {
            detectAgents().catch((error: unknown) => console.error(error));
          }}
        >
          {t(looking ? "onboarding.checking" : "onboarding.checkAgain")}
        </Button>
      </SettingRow>
    </SettingsSection>
  );
}
