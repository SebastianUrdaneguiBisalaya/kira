import { useShortcutText } from "#hooks/use-shortcut-text";
import type { ActionId } from "#lib/keymap";

/** The keys of an action as the user sees them, in muted text; nothing if it has none. */
export function ShortcutHint({ action }: { action: ActionId }) {
  const shortcut = useShortcutText(action);
  return shortcut ? <span className="opacity-70">{shortcut}</span> : null;
}
