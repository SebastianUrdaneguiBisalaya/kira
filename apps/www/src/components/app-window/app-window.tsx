"use client";

import { useRef } from "react";

import { useFitScale } from "#hooks/use-fit-scale";

import { WindowFrame } from "./window-frame";

/**
 * A replica of the Kira window, built from the app's own components and filling its box. It is a
 * picture: nothing in it takes focus or input.
 */
export function AppWindow() {
  const box = useRef<HTMLDivElement>(null);
  const fit = useFitScale(box);

  return (
    <figure
      aria-label="The Kira window: sessions of four projects on the left, a conversation where Claude Code and Codex share the work in the middle, and the subagents and the changes on the right"
      className="@container mx-auto my-0 w-full max-w-[1240px]"
    >
      {/* Keeps its room before the window is measured, so nothing moves when it shows. */}
      <div
        ref={box}
        className="relative h-[42rem] overflow-hidden rounded-xl @min-[620px]:aspect-[900/940] @min-[620px]:h-auto @min-[960px]:aspect-[1240/940]"
      >
        {fit && (
          <WindowFrame
            variant={fit.variant}
            scene="team"
            style={{ width: fit.width, height: fit.height, transform: `scale(${fit.scale})` }}
          />
        )}
      </div>
    </figure>
  );
}
