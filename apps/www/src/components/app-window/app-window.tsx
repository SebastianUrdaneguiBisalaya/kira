"use client";

import { useRef } from "react";

import { useFitScale } from "#hooks/use-fit-scale";

import { Chat } from "./chat";
import { MenuBar } from "./menu-bar";
import { Panel } from "./panel";
import { Sidebar } from "./sidebar";
import { StatusBar } from "./status-bar";

/**
 * A replica of the Kira window, built from the app's own components and filling its box. It is a
 * picture: nothing in it takes focus or input.
 */
export function AppWindow() {
  const box = useRef<HTMLDivElement>(null);
  const fit = useFitScale(box);
  const narrow = fit?.variant === "narrow";

  return (
    <figure
      ref={box}
      aria-label="The Kira window: sessions on the left, a conversation waiting for approval in the middle, its changes on the right"
      className="m-0 flex size-full items-center justify-center overflow-hidden"
    >
      {fit && (
        // Holds the room the scaled window takes, so it can be centred.
        <div
          className="relative"
          style={{ width: fit.width * fit.scale, height: fit.height * fit.scale }}
        >
          <div
            inert
            // The app's neutral dark theme and heading font, whatever the page around it uses.
            data-tint="neutral"
            style={
              {
                width: fit.width,
                height: fit.height,
                transform: `scale(${fit.scale})`,
                "--font-title": '"Space Grotesk Variable", ui-sans-serif, sans-serif',
              } as React.CSSProperties
            }
            className="absolute top-0 left-0 flex origin-top-left flex-col overflow-hidden rounded-xl border bg-background text-sm text-foreground shadow-[0_30px_80px_#0008]"
          >
            <MenuBar compact={narrow} />
            <div className="flex min-h-0 flex-1">
              {!narrow && <Sidebar />}
              <Chat />
              {fit.variant === "full" && <Panel />}
            </div>
            <StatusBar narrow={narrow} />
          </div>
        </div>
      )}
    </figure>
  );
}
