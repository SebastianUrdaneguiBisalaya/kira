import type { AgentModel, ModelId, ProviderId, ProviderInfo, Settings } from "@kira/ipc";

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

/** What an agent uses for a task or a review. */
export type GuestChoice = ModelChoice & AgentModel;

/**
 * The first of these the agent still offers: what was chosen for that session, what the session
 * itself uses if it is of this agent, what the settings say, the default model of new sessions if
 * it is of this agent, and the first of its list. The backend follows the same order.
 */
export function guestChoice(
  saved: Settings | null,
  provider: ProviderInfo,
  chosen: AgentModel | undefined,
  own: GuestChoice | null = null,
): GuestChoice | null {
  const ownModel = own?.provider === provider.id ? own : undefined;
  for (const option of [chosen, ownModel, saved?.agentModels[provider.id]]) {
    if (option && provider.models.some((item) => item.id === option.model)) {
      return { provider: provider.id, model: option.model, effort: option.effort };
    }
  }
  const model = defaultChoice(saved, [provider]);
  return model && { ...model, effort: null };
}

/** The choice with another model or effort. A model without that effort uses its default. */
export function changeGuest(
  providers: ProviderInfo[],
  current: GuestChoice,
  change: Partial<AgentModel>,
): GuestChoice {
  const next = { ...current, ...change };
  const efforts = findModel(providers, next)?.efforts ?? [];
  return next.effort && !efforts.includes(next.effort) ? { ...next, effort: null } : next;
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
