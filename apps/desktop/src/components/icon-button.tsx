import type { ComponentProps, ReactNode } from "react";

import { ShortcutHint } from "#components/shortcut-hint";
import type { ActionId } from "#lib/keymap";
import { Button } from "@kira/ui/components/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

/** An icon button that names itself, and shows its shortcut, in a tooltip on hover and focus. */
export function IconButton({
  label,
  action,
  pressed,
  variant = "ghost",
  onClick,
  children,
}: {
  label: string;
  /** The shortcut shown next to the label. */
  action?: ActionId;
  pressed?: boolean;
  variant?: ComponentProps<typeof Button>["variant"];
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Button
            variant={variant}
            size="icon-sm"
            aria-label={label}
            aria-pressed={pressed}
            onClick={onClick}
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="bottom">
        {label}
        {action && <ShortcutHint action={action} />}
      </TooltipContent>
    </Tooltip>
  );
}
