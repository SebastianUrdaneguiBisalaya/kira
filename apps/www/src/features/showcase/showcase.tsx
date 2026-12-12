"use client";

import { useRef } from "react";

import { FeaturePane } from "./feature-pane";
import { panes } from "./panes";
import { usePaneWipe } from "./use-pane-wipe";

/** What the app does, one screen for each feature. */
export function Showcase() {
  const section = useRef<HTMLElement>(null);
  usePaneWipe(section);

  return (
    <section
      ref={section}
      id="features"
      aria-label="Features"
      className="relative motion-safe:h-svh motion-safe:overflow-hidden"
    >
      {panes.map((pane) => (
        <FeaturePane key={pane.id} pane={pane} />
      ))}
    </section>
  );
}
