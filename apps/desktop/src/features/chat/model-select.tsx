import type { ModelId, ProviderId } from "@kira/ipc";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@kira/ui/components/select";

import { useText } from "../preferences/store";
import type { Providers } from "./use-providers";

/** A model and the provider that serves it. */
export interface ModelChoice {
  provider: ProviderId;
  model: ModelId;
}

const keyOf = (choice: ModelChoice) => `${choice.provider}\n${choice.model}`;

/** The models to pick from, grouped by provider. `only` keeps a started session on its own provider. */
export function ModelSelect({
  choice,
  providers,
  only,
  disabled,
  onChange,
}: {
  choice: ModelChoice | null;
  providers: Providers;
  only?: ProviderId;
  disabled?: boolean;
  onChange: (choice: ModelChoice) => void;
}) {
  const t = useText();
  const groups = providers.providers
    .filter((provider) => !only || provider.id === only)
    .map((provider) => ({
      id: provider.id,
      name: providers.names[provider.id] ?? provider.id,
      items: provider.models.map((model) => ({
        value: keyOf({ provider: provider.id, model: model.id }),
        label: model.name,
      })),
    }));
  const items = groups.flatMap((group) => group.items);

  return (
    <Select
      items={items}
      value={choice ? keyOf(choice) : null}
      disabled={disabled || items.length === 0}
      onValueChange={(value) => {
        const [provider, model] = value?.split("\n") ?? [];
        if (provider && model) {
          onChange({ provider, model });
        }
      }}
    >
      <SelectTrigger
        size="sm"
        aria-label={t("chat.model.label")}
        className="w-auto border-0 bg-transparent shadow-none"
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {groups.map((group) => (
          <SelectGroup key={group.id}>
            <SelectLabel>{group.name}</SelectLabel>
            {group.items.map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectGroup>
        ))}
      </SelectContent>
    </Select>
  );
}
