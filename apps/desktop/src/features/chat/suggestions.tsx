import { FileIcon, SquareSlashIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import { Command, CommandGroup, CommandItem, CommandList } from "@kira/ui/components/command";

import { useText } from "../preferences/store";
import { AgentName } from "./agent-name";
import type { Suggestion } from "./use-suggestions";

/** The heading of each kind, in the order they are listed. */
const groups = [
  ["agent", "chat.suggestions.agents"],
  ["file", "chat.suggestions.files"],
  ["command", "chat.suggestions.commands"],
] as const;

const idOf = (item: Suggestion) => `${item.kind}:${item.value}`;

/**
 * The list above the message box while an `@` or `/` word is typed. Focus stays in the box, so the
 * box moves `active` with the arrow keys and picking happens here.
 */
export function Suggestions({
  items,
  active,
  message,
  onPick,
}: {
  items: Suggestion[];
  active: number;
  /** What to say when there is nothing to pick; nothing is drawn while it is `null` and the list is empty. */
  message: string | null;
  onPick: (item: Suggestion) => void;
}) {
  const t = useText();
  const first = items[0];
  const current = items[active] ?? first;
  const currentId = current ? idOf(current) : null;
  const firstId = first ? idOf(first) : null;
  const highlighted = useRef<HTMLDivElement>(null);
  // The list only follows a selection it moves itself, and this one is moved from the message box.
  useEffect(() => {
    const element = highlighted.current;
    const list = element?.closest("[cmdk-list]");
    if (currentId === firstId && list) {
      // All the way up, so the heading shows again.
      list.scrollTop = 0;
    } else {
      element?.scrollIntoView({ block: "nearest" });
    }
  }, [currentId, firstId]);

  if (!current) {
    return message ? (
      <div className="absolute inset-x-0 bottom-full mb-2 rounded-xl border bg-popover px-3 py-2 text-muted-foreground shadow-md">
        {message}
      </div>
    ) : null;
  }
  return (
    <Command
      shouldFilter={false}
      value={idOf(current)}
      // A click must not take the focus away from the message box.
      onMouseDown={(event) => event.preventDefault()}
      className="absolute inset-x-0 bottom-full mb-2 h-auto max-h-60 rounded-xl border shadow-md"
    >
      <CommandList>
        {groups.map(([kind, heading]) => {
          const own = items.filter((item) => item.kind === kind);
          return (
            own.length > 0 && (
              <CommandGroup key={kind} heading={t(heading)}>
                {own.map((item) => (
                  <CommandItem
                    key={idOf(item)}
                    ref={idOf(item) === currentId ? highlighted : undefined}
                    value={idOf(item)}
                    onSelect={() => onPick(item)}
                  >
                    {item.kind === "agent" ? (
                      <AgentName agent={item.value} />
                    ) : (
                      <>
                        {item.kind === "file" ? <FileIcon /> : <SquareSlashIcon />}
                        <span className="min-w-0 truncate">
                          {item.kind === "command" ? `/${item.value}` : item.value}
                        </span>
                      </>
                    )}
                    {item.hint && (
                      <span className="ml-2 min-w-0 truncate text-muted-foreground">
                        {item.hint}
                      </span>
                    )}
                  </CommandItem>
                ))}
              </CommandGroup>
            )
          );
        })}
      </CommandList>
    </Command>
  );
}
