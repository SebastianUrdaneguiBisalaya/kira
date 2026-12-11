import { formatHotkey } from "@usehotkeys/core";
import { useShortcuts } from "@usehotkeys/react";

import type { ActionId } from "#lib/keymap";

/** The keys of an action as the user sees them (`⌘B`), following any change; `undefined` if it has none. */
export function useShortcutText(action: ActionId): string | undefined {
  const keys = useShortcuts().find((shortcut) => shortcut.action === action)?.keys[0];
  return keys ? formatHotkey(keys) : undefined;
}
