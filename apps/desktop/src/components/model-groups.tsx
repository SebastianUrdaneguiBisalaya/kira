import { ProviderIcon } from "#components/provider-icon";
import type { ModelId, ProviderId } from "@kira/ipc";
import { CommandGroup, CommandItem } from "@kira/ui/components/command";

/** A model and the provider that serves it. */
export interface ModelChoice {
  provider: ProviderId;
  model: ModelId;
}

/** The models of one provider, under its name. */
export interface ModelGroup {
  id: ProviderId;
  name: string;
  models: { id: ModelId; name: string }[];
}

/**
 * The models grouped by provider, as command groups. Shared by the composer menu and the settings
 * picker so both list models the same way. Render it inside a `Command`.
 */
export function ModelGroups({
  groups,
  choice,
  onChoice,
}: {
  groups: ModelGroup[];
  choice: ModelChoice | null;
  onChoice: (choice: ModelChoice) => void;
}) {
  return groups.map((group) => (
    <CommandGroup key={group.id} heading={group.name}>
      {group.models.map((model) => (
        <CommandItem
          key={model.id}
          value={`model:${group.id}:${model.id}`}
          data-checked={choice?.provider === group.id && choice.model === model.id}
          className="text-xs"
          onSelect={() => onChoice({ provider: group.id, model: model.id })}
        >
          <ProviderIcon provider={group.id} className="size-3.5" />
          {model.name}
        </CommandItem>
      ))}
    </CommandGroup>
  ));
}
