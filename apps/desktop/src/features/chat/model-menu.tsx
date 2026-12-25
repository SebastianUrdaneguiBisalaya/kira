import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";

import { ModelGroups } from "#components/model-groups";
import { ProviderIcon } from "#components/provider-icon";
import { useIgnoreStillPointer } from "#hooks/use-ignore-still-pointer";
import { findModel } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import type { Effort, PermissionMode, ProviderId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Command, CommandGroup, CommandItem, CommandList } from "@kira/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";

import type { Providers } from "../agents/store";
import { useText } from "../preferences/store";

const noModes: PermissionMode[] = [];

/**
 * The model, its effort and the permission mode, behind one button that reads like "Opus 4.6 High".
 * Built from the popover and the command list, with its own look: the select lists one thing, and
 * these are three. A guest agent only has a model: its menu gets no effort and no modes.
 */
export function ModelMenu({
  label,
  choice,
  providers,
  only,
  effort = null,
  mode,
  modes = noModes,
  disabled,
  onChoice,
  onEffort,
  onMode,
}: {
  /** Names the button for assistive technology. */
  label: string;
  choice: ModelChoice | null;
  providers: Providers;
  /** Keeps a started session on its own provider. */
  only?: ProviderId;
  effort?: Effort | null;
  mode?: PermissionMode;
  modes?: PermissionMode[];
  disabled?: boolean;
  onChoice: (choice: ModelChoice) => void;
  onEffort?: (effort: Effort | null) => void;
  onMode?: (mode: PermissionMode) => void;
}) {
  const t = useText();
  const ignoreStillPointer = useIgnoreStillPointer();
  const [open, setOpen] = useState(false);
  const groups = providers.providers
    .filter((provider) => !only || provider.id === only)
    .map((provider) => ({
      id: provider.id,
      name: providers.names[provider.id] ?? provider.id,
      models: provider.models,
    }));
  const current = findModel(providers.providers, choice);
  const efforts = current?.efforts ?? [];
  const reading = [current?.name, effort ? t(`chat.effort.${effort}`) : null]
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
            aria-label={label}
            title={label}
            className="gap-1.5 px-2 text-xs font-normal text-muted-foreground hover:text-foreground"
          />
        }
      >
        {choice && <ProviderIcon provider={choice.provider} className="size-3.5" />}
        <span className="truncate">{reading}</span>
        <ChevronDownIcon className="size-3" />
      </PopoverTrigger>
      <PopoverContent side="top" align="end" className="w-56 gap-0 p-0 text-xs">
        <Command onPointerMoveCapture={ignoreStillPointer}>
          <CommandList className="max-h-80">
            <ModelGroups
              groups={groups}
              choice={choice}
              onChoice={(next) => {
                onChoice(next);
                setOpen(false);
              }}
            />
            {onEffort && efforts.length > 0 && (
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
            {onMode && modes.length > 1 && (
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
