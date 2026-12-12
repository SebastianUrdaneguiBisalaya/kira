import { memo } from "react";

import { useShortcutText } from "#hooks/use-shortcut-text";
import type { ActionId } from "#lib/keymap";
import type { MessageKey } from "@kira/i18n";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@kira/ui/components/dialog";
import { Kbd } from "@kira/ui/components/kbd";

import { useText } from "../preferences/store";

/** Every action of the keymap with its description, in the order the user meets them. */
const ROWS: readonly (readonly [ActionId, MessageKey])[] = [
  ["newSession", "shortcuts.newSession"],
  ["openPalette", "shortcuts.openPalette"],
  ["focusComposer", "shortcuts.focusComposer"],
  ["stopSession", "shortcuts.stopSession"],
  ["cycleMode", "shortcuts.cycleMode"],
  ["goBack", "shortcuts.goBack"],
  ["goForward", "shortcuts.goForward"],
  ["toggleSidebar", "shortcuts.toggleSidebar"],
  ["togglePanel", "shortcuts.togglePanel"],
  ["toggleTerminal", "shortcuts.toggleTerminal"],
  ["openSettings", "shortcuts.openSettings"],
];

/** One shortcut: what it does, then its keys. */
const Row = memo(function Row({ action, label }: { action: ActionId; label: string }) {
  const keys = useShortcutText(action);
  return (
    <li className="flex items-center justify-between gap-4 border-t py-2.5 text-sm first:border-t-0">
      <span>{label}</span>
      {keys && <Kbd>{keys}</Kbd>}
    </li>
  );
});

/** The list of every keyboard shortcut of the app, opened from the menu bar. */
export function ShortcutsDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const t = useText();
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] [scrollbar-gutter:stable] overflow-auto sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t("shortcuts.title")}</DialogTitle>
          <DialogDescription>{t("shortcuts.description")}</DialogDescription>
        </DialogHeader>
        <ul className="flex flex-col">
          {ROWS.map(([action, key]) => (
            <Row key={action} action={action} label={t(key)} />
          ))}
        </ul>
      </DialogContent>
    </Dialog>
  );
}
