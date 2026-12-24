import { Suspense, lazy, useCallback, useEffect, useState } from "react";
import type { ComponentProps, ReactNode } from "react";

import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogPortal,
  DialogTitle,
} from "@kira/ui/components/dialog";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { useDiff } from "./diff-store";
import { ReviewBar } from "./review-bar";

/** Heavy, so it is read the first time a file is selected. */
const DiffView = lazy(() => import("./diff-view"));

type OnOpenChange = NonNullable<ComponentProps<typeof Dialog>["onOpenChange"]>;

/**
 * The messages area, which the diff of a changed file covers while it is open. Only this area is
 * covered: the sidebar and the panel stay usable, so another file can be chosen from the panel
 * without closing the diff.
 */
export function DiffArea({ children }: { children: ReactNode }) {
  const t = useText();
  const [area, setArea] = useState<HTMLDivElement | null>(null);
  const shown = useDiff((state) => state.shown);
  const close = useDiff((state) => state.close);
  const change = useLive((state) =>
    shown !== null && shown.session === state.session?.id
      ? (state.changes.find((found) => found.path === shown.path) ?? null)
      : null,
  );
  const session = shown?.session ?? null;
  const dir = useLive((state) => state.session?.workingDir ?? null);
  const open = change !== null && dir !== null && session !== null;

  // Leaving the chat closes it.
  useEffect(() => close, [close]);

  // Neither going back to the session nor changing the file again may open it by itself.
  useEffect(() => {
    if (shown !== null && change === null) {
      close();
    }
  }, [shown, change, close]);

  const onOpenChange = useCallback<OnOpenChange>(
    (next, details) => {
      if (next) {
        return;
      }
      const { reason, event } = details;
      const target = event.target instanceof Element ? event.target : null;
      const outside = !area?.contains(target);
      // Using the sidebar or the panel leaves the diff open, and Escape in a menu or a dialog
      // opened from them closes only that one. While writing a comment it belongs to its editor,
      // which may be gone already.
      if (
        reason === "focus-out" ||
        (reason === "outside-press" && outside) ||
        (reason === "escape-key" &&
          target?.closest(outside ? "form, [data-base-ui-portal]" : "form"))
      ) {
        details.cancel();
        return;
      }
      close();
    },
    [area, close],
  );

  return (
    // `contain-layout` makes the dialog and its backdrop, both fixed, fill this area and not the window.
    <div ref={setArea} className="h-full contain-layout">
      <div className="h-full" inert={open}>
        {children}
      </div>
      <Dialog open={open} onOpenChange={onOpenChange} modal={false}>
        {/* The portal of the content goes inside this one. */}
        <DialogPortal container={area}>
          <DialogContent className="top-3 left-3 flex h-[calc(100%-1.5rem)] w-[calc(100%-1.5rem)] max-w-none translate-x-0 translate-y-0 flex-col gap-3 sm:max-w-none">
            <DialogHeader className="pr-8">
              <DialogTitle className="truncate font-mono text-sm leading-normal">
                {change?.path}
              </DialogTitle>
            </DialogHeader>
            {open && (
              // A new file starts at the top, without the lines of the previous one.
              <section
                key={change.path}
                aria-label={change.path}
                // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- the arrow keys scroll it only when focused
                tabIndex={0}
                className="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-auto rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
              >
                <Suspense
                  fallback={
                    <p className="text-xs text-muted-foreground">{t("panel.diff.loading")}</p>
                  }
                >
                  <DiffView session={session} dir={dir} change={change} />
                </Suspense>
              </section>
            )}
            {session !== null && <ReviewBar session={session} />}
          </DialogContent>
        </DialogPortal>
      </Dialog>
    </div>
  );
}
