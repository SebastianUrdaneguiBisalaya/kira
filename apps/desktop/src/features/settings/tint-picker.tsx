import type { Tint } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { save, usePreferences, useText } from "../preferences/store";

const tints: Tint[] = [
  "neutral",
  "rose",
  "coral",
  "sand",
  "lime",
  "green",
  "teal",
  "blue",
  "indigo",
  "lavender",
  "plum",
];

/** A skeleton of the app window, painted by the theme tokens of its color in the current mode. */
function WindowPreview({ tint }: { tint: Tint }) {
  return (
    <span
      aria-hidden
      data-tint={tint}
      className="flex h-24 w-40 overflow-hidden rounded-md border bg-background"
    >
      <span className="flex w-14 flex-col gap-1.5 border-r bg-sidebar p-1.5">
        <span className="flex gap-1">
          {/* The window buttons of macOS keep their colors in every theme. */}
          <span className="size-1.5 rounded-full bg-[#ff5f57]" />
          <span className="size-1.5 rounded-full bg-[#febc2e]" />
          <span className="size-1.5 rounded-full bg-[#28c840]" />
        </span>
        <span className="mt-1 h-1.5 w-8 rounded-full bg-muted-foreground/40" />
        <span className="h-2.5 rounded-sm bg-sidebar-accent" />
        <span className="h-1.5 w-9 rounded-full bg-muted-foreground/40" />
        <span className="h-1.5 w-7 rounded-full bg-muted-foreground/40" />
      </span>
      <span className="flex flex-1 flex-col gap-1.5 p-2">
        <span className="h-2.5 w-12 self-end rounded-full bg-muted" />
        <span className="h-1.5 w-20 rounded-full bg-foreground/30" />
        <span className="h-1.5 w-16 rounded-full bg-foreground/30" />
        <span className="mt-auto flex h-5 items-center justify-end rounded-md border bg-card px-1">
          <span className="h-2.5 w-4 rounded-sm bg-primary" />
        </span>
      </span>
    </span>
  );
}

/** The colors of the interface, as a row of window previews. Choosing one repaints the app. */
export function TintPicker() {
  const t = useText();
  const tint = usePreferences((state) => state.saved?.tint ?? "neutral");

  return (
    <fieldset
      aria-label={t("settings.appearance.tint")}
      className="flex min-w-0 gap-1 overflow-x-auto pb-2"
    >
      {tints.map((option) => (
        <Button
          key={option}
          variant={option === tint ? "secondary" : "ghost"}
          aria-pressed={option === tint}
          className="h-auto shrink-0 flex-col gap-1.5 p-1.5"
          onClick={() => save({ tint: option })}
        >
          <WindowPreview tint={option} />
          {t(`settings.appearance.tint.${option}`)}
        </Button>
      ))}
    </fieldset>
  );
}
