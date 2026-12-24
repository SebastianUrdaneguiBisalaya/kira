import type { ModelId, ProviderId, ProviderInfo } from "@kira/ipc";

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
