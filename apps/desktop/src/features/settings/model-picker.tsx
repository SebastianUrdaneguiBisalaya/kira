import { ChevronDownIcon } from "lucide-react";
import { useCallback, useState } from "react";

import { ModelGroups } from "#components/model-groups";
import type { ModelGroup } from "#components/model-groups";
import { ProviderIcon } from "#components/provider-icon";
import { useIgnoreStillPointer } from "#hooks/use-ignore-still-pointer";
import type { ModelChoice } from "#lib/models";
import { Button } from "@kira/ui/components/button";
import { Command, CommandList } from "@kira/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";

/** Picks a model from the list grouped by provider, the same list the composer shows. */
export function ModelPicker({
  label,
  groups,
  choice,
  disabled,
  onChoice,
}: {
  /** Names the control for assistive technology; the row shows it. */
  label: string;
  groups: ModelGroup[];
  choice: ModelChoice | null;
  disabled?: boolean;
  onChoice: (choice: ModelChoice) => void;
}) {
  const ignoreStillPointer = useIgnoreStillPointer();
  const [open, setOpen] = useState(false);
  const current = groups
    .find((group) => group.id === choice?.provider)
    ?.models.find((model) => model.id === choice?.model);
  const choose = useCallback(
    (next: ModelChoice) => {
      onChoice(next);
      setOpen(false);
    },
    [onChoice],
  );

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="outline"
            disabled={disabled}
            aria-label={label}
            className="w-52 justify-between font-normal"
          />
        }
      >
        <span className="flex min-w-0 items-center gap-2">
          {choice && current && <ProviderIcon provider={choice.provider} className="size-3.5" />}
          <span className="truncate">{current?.name}</span>
        </span>
        <ChevronDownIcon className="size-4 text-muted-foreground" />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-56 gap-0 p-0 text-xs">
        <Command onPointerMoveCapture={ignoreStillPointer}>
          <CommandList className="max-h-80">
            <ModelGroups groups={groups} choice={choice} onChoice={choose} />
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
