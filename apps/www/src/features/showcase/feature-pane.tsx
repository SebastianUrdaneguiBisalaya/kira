"use client";

import { useRef } from "react";

import { AppSpotlight } from "#components/app-window/app-spotlight";
import { cn } from "@kira/ui/lib/utils";

import type { Pane } from "./panes";
import { useSeen } from "./use-seen";

/**
 * One full screen: the feature in words and the part of the app that does it. `reversed` puts the
 * app before the words on a wide screen.
 */
export function FeaturePane({ pane, reversed }: { pane: Pane; reversed: boolean }) {
  const article = useRef<HTMLElement>(null);
  const seen = useSeen(article);
  const rise = cn(
    "motion-safe:transition-[opacity,translate] motion-safe:duration-700 motion-safe:ease-out",
    !seen && "motion-safe:translate-y-8 motion-safe:opacity-0",
  );

  return (
    <article
      ref={article}
      className={cn(
        "mx-auto flex min-h-svh max-w-[calc(1240px+10vw)] flex-col gap-5 px-[max(5vw,1.25rem)] pt-20 pb-10",
        "min-[900px]:grid min-[900px]:h-svh min-[900px]:min-h-[36rem] min-[900px]:gap-[6vw] min-[900px]:pt-24 min-[900px]:pb-10",
        reversed ? "min-[900px]:grid-cols-[7fr_5fr]" : "min-[900px]:grid-cols-[5fr_7fr]",
      )}
    >
      <div className={cn("self-center", reversed && "min-[900px]:order-2", rise)}>
        <h2 className="font-heading text-[clamp(1.875rem,min(3.6vw,7vh),3.5rem)] leading-[1.08] font-medium tracking-[-0.035em] text-balance">
          {pane.title}
        </h2>
        <p className="mt-4 max-w-[29em] text-base text-pretty text-muted-foreground min-[900px]:mt-5 min-[900px]:text-[1.0625rem]">
          {pane.text}
        </p>
      </div>
      {/* Stacked, the box has no definite height, so the app is stretched over it instead. */}
      <div
        className={cn(
          "relative min-h-[26rem] flex-1 min-[900px]:min-h-0",
          // Stacked, the app follows the words instead of showing before them.
          "max-[900px]:motion-safe:transition-opacity max-[900px]:motion-safe:delay-500 max-[900px]:motion-safe:duration-700",
          !seen && "max-[900px]:motion-safe:opacity-0",
        )}
      >
        <div className="absolute inset-0">
          <AppSpotlight scene={pane.scene} parts={pane.parts} label={pane.label} focused={seen} />
        </div>
      </div>
    </article>
  );
}
