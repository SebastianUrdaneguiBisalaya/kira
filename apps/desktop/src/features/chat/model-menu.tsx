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
import { Separator } from "@kira/ui/components/separator";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@kira/ui/components/tabs";

import type { Providers } from "../agents/store";
import { useText } from "../preferences/store";

const noModes: PermissionMode[] = [];

/** What an agent uses, and what can be changed of it. */
export interface MenuAgent {
  choice: ModelChoice | null;
  providers: Providers;
  /** Offers only the models of this provider: that of a started session or a mentioned agent. */
  only?: ProviderId;
  effort: Effort | null;
  mode?: PermissionMode;
  /** Empty for a mentioned agent: the mode of a task is not chosen. */
  modes?: PermissionMode[];
  disabled?: boolean;
  onChoice: (choice: ModelChoice) => void;
  onEffort: (effort: Effort | null) => void;
  onMode?: (mode: PermissionMode) => void;
}

/** A mentioned agent. */
export type MenuGuest = MenuAgent & { id: ProviderId };

const MAIN = "main";
/** An agent of the same provider as the main one can be mentioned too, so its id is not enough. */
const guestTab = (id: ProviderId) => `guest:${id}`;

/** Says the model and effort of an agent, such as "Opus 4.6 High". */
function useReading() {
  const t = useText();
  return ({ providers, choice, effort }: MenuAgent) =>
    [
      findModel(providers.providers, choice)?.name ?? choice?.model,
      effort ? t(`chat.effort.${effort}`) : null,
    ]
      .filter(Boolean)
      .join(" ");
}

const nameOf = ({ providers, choice }: MenuAgent) =>
  choice ? (providers.names[choice.provider] ?? choice.provider) : "";

/** The models of an agent, the efforts of the chosen one and the permission modes. */
function AgentOptions({ agent, onChosen }: { agent: MenuAgent; onChosen?: () => void }) {
  const t = useText();
  const ignoreStillPointer = useIgnoreStillPointer();
  const { choice, providers, only, effort, mode, modes = noModes, disabled, onMode } = agent;
  const groups = providers.providers
    .filter((provider) => !only || provider.id === only)
    .map((provider) => ({
      id: provider.id,
      name: providers.names[provider.id] ?? provider.id,
      models: provider.models,
    }));
  const efforts = findModel(providers.providers, choice)?.efforts ?? [];

  return (
    // Focusable, so the arrow keys reach the list without a search box.
    <Command
      tabIndex={0}
      className="outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
      onPointerMoveCapture={ignoreStillPointer}
    >
      <CommandList className="max-h-80">
        <ModelGroups
          groups={groups}
          choice={choice}
          disabled={disabled}
          onChoice={(next) => {
            agent.onChoice(next);
            onChosen?.();
          }}
        />
        {efforts.length > 0 && (
          <CommandGroup heading={t("chat.effort.label")}>
            {[null, ...efforts].map((level) => (
              <CommandItem
                key={level ?? "default"}
                value={`effort:${level ?? "default"}`}
                data-checked={effort === level}
                disabled={disabled}
                className="text-xs"
                onSelect={() => agent.onEffort(level)}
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
                disabled={disabled}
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
  );
}

/** An agent in the left column, with what it uses under its name. */
function AgentTab({ value, group, agent }: { value: string; group: string; agent: MenuAgent }) {
  const reading = useReading()(agent);
  const name = nameOf(agent);
  return (
    <TabsTrigger
      value={value}
      aria-label={`${group}: ${name}, ${reading}`}
      className="h-auto flex-none items-start gap-2 px-2 py-1.5 text-left text-xs"
    >
      {agent.choice && (
        <ProviderIcon provider={agent.choice.provider} className="mt-px size-3.5 shrink-0" />
      )}
      <span className="flex min-w-0 flex-col">
        <span className="truncate">{name}</span>
        <span className="truncate font-normal text-muted-foreground">{reading}</span>
      </span>
    </TabsTrigger>
  );
}

/** The agents of a message on the left, and the options of the selected one on the right. */
function AgentColumns({ main, guests }: { main: MenuAgent; guests: MenuGuest[] }) {
  const t = useText();
  const [picked, setPicked] = useState<string | null>(null);
  const agents = [
    { tab: MAIN, agent: main },
    ...guests.map((guest) => ({ tab: guestTab(guest.id), agent: guest })),
  ];
  // While the main agent works it cannot be changed, so the first one that can is shown.
  const shown =
    agents.find(({ tab }) => tab === picked) ??
    agents.find(({ agent }) => !agent.disabled) ??
    agents[0];
  if (!shown) {
    return null;
  }
  const heading = "px-2 py-1.5 text-xs font-medium text-muted-foreground";

  return (
    <Tabs
      orientation="vertical"
      value={shown.tab}
      onValueChange={(value: string) => setPicked(value)}
      className="min-h-0 gap-0"
    >
      <TabsList
        activateOnFocus
        aria-label={t("chat.menu.agents")}
        className="max-h-82 w-44 shrink-0 items-stretch justify-start overflow-y-auto rounded-none border-r bg-transparent p-1"
      >
        <span aria-hidden="true" className={heading}>
          {t("chat.menu.main")}
        </span>
        <AgentTab value={MAIN} group={t("chat.menu.main")} agent={main} />
        <span aria-hidden="true" className={heading}>
          {t("chat.menu.mentioned")}
        </span>
        {guests.map((guest) => (
          <AgentTab
            key={guest.id}
            value={guestTab(guest.id)}
            group={t("chat.menu.mentioned")}
            agent={guest}
          />
        ))}
      </TabsList>
      {/* The list inside takes the focus itself. */}
      <TabsContent key={shown.tab} value={shown.tab} tabIndex={-1} className="min-w-0">
        <AgentOptions agent={shown.agent} />
      </TabsContent>
    </Tabs>
  );
}

/**
 * The model, effort and permission mode of the agent of the session, behind one button that reads
 * like "Opus 4.6 High". The agents mentioned in the message add their logo to it, and the menu then
 * shows every agent, to set the model and effort of each.
 */
export function ModelMenu({ main, guests }: { main: MenuAgent; guests: MenuGuest[] }) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const readingOf = useReading();
  const alone = guests.length === 0;
  const label = alone
    ? t("chat.menu.model")
    : [main, ...guests].map((agent) => `${nameOf(agent)}: ${readingOf(agent)}`).join(" · ");

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="sm"
            disabled={alone && (main.disabled || !findModel(main.providers.providers, main.choice))}
            aria-label={label}
            title={label}
            className="gap-1.5 px-2 text-xs font-normal text-muted-foreground hover:text-foreground"
          />
        }
      >
        {main.choice && <ProviderIcon provider={main.choice.provider} className="size-3.5" />}
        <span className="truncate">{readingOf(main)}</span>
        {!alone && (
          <>
            <Separator orientation="vertical" className="my-1" />
            {guests.map((guest) => (
              <ProviderIcon key={guest.id} provider={guest.id} className="size-3.5" />
            ))}
          </>
        )}
        <ChevronDownIcon className="size-3" />
      </PopoverTrigger>
      <PopoverContent
        side="top"
        align="end"
        className={`max-w-(--available-width) gap-0 p-0 text-xs ${alone ? "w-56" : "w-104"}`}
      >
        {alone ? (
          <AgentOptions agent={main} onChosen={() => setOpen(false)} />
        ) : (
          <AgentColumns main={main} guests={guests} />
        )}
      </PopoverContent>
    </Popover>
  );
}
