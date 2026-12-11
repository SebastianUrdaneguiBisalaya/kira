import { FileIcon, SquareSlashIcon } from "lucide-react";

import { Command, CommandGroup, CommandItem, CommandList } from "@kira/ui/components/command";

import { useText } from "../preferences/store";
import type { Suggestion } from "./use-suggestions";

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
  if (!first) {
    return message ? (
      <div className="absolute inset-x-0 bottom-full mb-2 rounded-xl border bg-popover px-3 py-2 text-muted-foreground shadow-md">
        {message}
      </div>
    ) : null;
  }
  const current = items[active] ?? first;
  return (
    <Command
      shouldFilter={false}
      value={idOf(current)}
      // A click must not take the focus away from the message box.
      onMouseDown={(event) => event.preventDefault()}
      className="absolute inset-x-0 bottom-full mb-2 h-auto max-h-60 rounded-xl border shadow-md"
    >
      <CommandList>
        <CommandGroup
          heading={
            first.kind === "file" ? t("chat.suggestions.files") : t("chat.suggestions.commands")
          }
        >
          {items.map((item) => (
            <CommandItem key={idOf(item)} value={idOf(item)} onSelect={() => onPick(item)}>
              {item.kind === "file" ? <FileIcon /> : <SquareSlashIcon />}
              <span className="min-w-0 truncate">
                {item.kind === "command" ? `/${item.value}` : item.value}
              </span>
              {item.hint && (
                <span className="ml-2 min-w-0 truncate text-muted-foreground">{item.hint}</span>
              )}
            </CommandItem>
          ))}
        </CommandGroup>
      </CommandList>
    </Command>
  );
}
