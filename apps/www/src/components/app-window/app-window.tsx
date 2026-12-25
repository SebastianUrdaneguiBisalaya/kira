"use client";

import { useRef } from "react";

import { useFitScale } from "#hooks/use-fit-scale";

import { SessionToast } from "./session-toast";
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
      ref={box}
      aria-label="The Kira window: sessions on the left, a conversation waiting for approval in the middle, its changes on the right, and a notification of another session"
      className="m-0 flex size-full items-center justify-center overflow-hidden"
    >
      {fit && (
        // Holds the room the scaled window takes, so it can be centred.
        <div
          className="relative"
          style={{ width: fit.width * fit.scale, height: fit.height * fit.scale }}
        >
          <WindowFrame
            variant={fit.variant}
            className="shadow-[0_30px_80px_#0008]"
            style={{ width: fit.width, height: fit.height, transform: `scale(${fit.scale})` }}
          >
            {/* The narrow window has no room for it beside the conversation. */}
            {fit.variant === "full" && <SessionToast />}
          </WindowFrame>
        </div>
      )}
    </figure>
  );
}
