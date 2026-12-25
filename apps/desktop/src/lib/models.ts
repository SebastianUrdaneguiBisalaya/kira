import type { ModelId, ProviderId, ProviderInfo, Settings } from "@kira/ipc";

/** A model and the provider that serves it. */
export interface ModelChoice {
  provider: ProviderId;
  model: ModelId;
}

/** A model with its name and the efforts it accepts, if its provider still offers it. */
export function findModel(providers: ProviderInfo[], choice: ModelChoice | null) {
  return providers
    .find((provider) => provider.id === choice?.provider)
    ?.models.find((model) => model.id === choice?.model);
}

/** The first model of the first provider that has one. */
export function firstChoice(providers: ProviderInfo[]): ModelChoice | null {
  const provider = providers.find((item) => item.models.length > 0);
  const model = provider?.models[0];
  return provider && model ? { provider: provider.id, model: model.id } : null;
}

/**
 * What an agent uses in another agent's session: the first of these it still offers, which are the
 * model chosen for that session, the one of the settings, the default of new sessions if it is of
 * this agent, and the first of its list.
 */
export function guestChoice(
  saved: Settings | null,
  provider: ProviderInfo,
  chosen: ModelId | undefined,
): ModelChoice | null {
  const model = [chosen, saved?.agentModels[provider.id]].find((id) =>
    provider.models.some((item) => item.id === id),
  );
  return model ? { provider: provider.id, model } : defaultChoice(saved, [provider]);
}

/**
 * What a new session starts with: the saved model or, if its agent was turned off or uninstalled,
 * the first available one. `providers` is `null` while they are read.
 */
export function defaultChoice(
  saved: Settings | null,
  providers: ProviderInfo[] | null,
): ModelChoice | null {
  const choice =
    saved?.sessionProvider && saved.sessionModel
      ? { provider: saved.sessionProvider, model: saved.sessionModel }
      : null;
  return !providers || findModel(providers, choice) ? choice : firstChoice(providers);
}
