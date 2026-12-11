import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";

import { ProviderIcon } from "#components/provider-icon";
import type { Effort, ModelId, PermissionMode, ProviderId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Command, CommandGroup, CommandItem, CommandList } from "@kira/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";

import { useText } from "../preferences/store";
import type { Providers } from "./use-providers";

/** A model and the provider that serves it. */
export interface ModelChoice {
  provider: ProviderId;
  model: ModelId;
}

/**
 * The model, its effort and the permission mode, behind one button that reads like "Opus 4.6 High".
 * Built from the popover and the command list, with its own look: the select lists one thing, and
 * these are three.
 */
export function ModelMenu({
  choice,
  providers,
  only,
  effort,
  efforts,
  mode,
  modes,
  disabled,
  onChoice,
  onEffort,
  onMode,
}: {
  choice: ModelChoice | null;
  providers: Providers;
  /** Keeps a started session on its own provider. */
  only?: ProviderId;
  effort: Effort | null;
  /** What the provider accepts; none hides the section. */
  efforts: Effort[];
  mode: PermissionMode;
  modes: PermissionMode[];
  disabled?: boolean;
  onChoice: (choice: ModelChoice) => void;
  onEffort: (effort: Effort | null) => void;
  onMode: (mode: PermissionMode) => void;
}) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const groups = providers.providers
    .filter((provider) => !only || provider.id === only)
    .map((provider) => ({
      id: provider.id,
      name: providers.names[provider.id] ?? provider.id,
      models: provider.models,
    }));
  const current = providers.providers
    .find((provider) => provider.id === choice?.provider)
    ?.models.find((model) => model.id === choice?.model);
  const label = [current?.name, effort ? t(`chat.effort.${effort}`) : null]
    .filter(Boolean)
    .join(" ");

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="sm"
            disabled={disabled || !current}
            aria-label={t("chat.menu.model")}
            className="gap-1.5 px-2 text-xs font-normal text-muted-foreground hover:text-foreground"
          />
        }
      >
        {choice && <ProviderIcon provider={choice.provider} className="size-3.5" />}
        <span className="truncate">{label}</span>
        <ChevronDownIcon className="size-3" />
      </PopoverTrigger>
      <PopoverContent side="top" align="end" className="w-56 gap-0 p-0 text-xs">
        <Command>
          <CommandList className="max-h-80">
            {groups.map((group) => (
              <CommandGroup key={group.id} heading={group.name}>
                {group.models.map((model) => (
                  <CommandItem
                    key={model.id}
                    value={`model:${group.id}:${model.id}`}
                    data-checked={choice?.provider === group.id && choice.model === model.id}
                    className="text-xs"
                    onSelect={() => {
                      onChoice({ provider: group.id, model: model.id });
                      setOpen(false);
                    }}
                  >
                    <ProviderIcon provider={group.id} className="size-3.5" />
                    {model.name}
                  </CommandItem>
                ))}
              </CommandGroup>
            ))}
            {efforts.length > 0 && (
              <CommandGroup heading={t("chat.effort.label")}>
                {[null, ...efforts].map((level) => (
                  <CommandItem
                    key={level ?? "default"}
                    value={`effort:${level ?? "default"}`}
                    data-checked={effort === level}
                    className="text-xs"
                    onSelect={() => onEffort(level)}
                  >
                    {level ? t(`chat.effort.${level}`) : t("chat.effort.default")}
                  </CommandItem>
                ))}
              </CommandGroup>
            )}
            {modes.length > 1 && (
              <CommandGroup heading={t("chat.menu.permissions")}>
                {modes.map((value) => (
                  <CommandItem
                    key={value}
                    value={`mode:${value}`}
                    data-checked={mode === value}
                    className="text-xs"
                    onSelect={() => onMode(value)}
                  >
                    {t(`permissionMode.${value}`)}
                  </CommandItem>
                ))}
              </CommandGroup>
            )}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
