import type { RefObject } from "react";
import { useEffect, useMemo, useState } from "react";

import { appScale } from "#hooks/use-fit-scale";

import type { Box } from "./camera";
import { hidesSidebar } from "./window-frame";
import type { Scene } from "./window-frame";

/** Parts that the narrow window has, so a phone can show them without cropping. */
const narrowParts = new Set([
  "approval",
  "restore",
  "usage",
  "comment",
  "guest",
  "agent-comment",
  "statistics",
]);

const sizes = {
  full: { width: 1180, height: 720 },
  narrow: { width: 390, height: 640 },
} as const;

/**
 * Measures the stage, picks the window that goes in it and finds the parts to point out, in the
 * window's own pixels. The narrow window shows only those it has. `parts` has to be a stable array.
 */
export function useSpotlight(
  stage: RefObject<HTMLElement | null>,
  frame: RefObject<HTMLDivElement | null>,
  parts: readonly string[],
  scene?: Scene,
) {
  const [area, setArea] = useState<{ width: number; height: number } | null>(null);
  const [holes, setHoles] = useState<Box[]>([]);

  useEffect(() => {
    const node = stage.current;
    if (!node) return;
    const observer = new ResizeObserver(() =>
      setArea({ width: node.clientWidth, height: node.clientHeight }),
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [stage]);

  const variant: keyof typeof sizes =
    area && area.width < 620 && parts.some((part) => narrowParts.has(part)) ? "narrow" : "full";
  const shown = area !== null;

  useEffect(() => {
    const window = frame.current;
    // A change of variant mounts other elements, which have to be found again.
    if (!shown || !variant || !window) return;
    const targets = parts.flatMap((part) => [
      ...window.querySelectorAll<HTMLElement>(`[data-part="${part}"]`),
    ]);
    // Fires once on observe, and again when fonts or content change a size.
    const observer = new ResizeObserver(() => {
      const origin = window.getBoundingClientRect();
      // What the window is scaled by; moving it does not change the result.
      const scale = origin.width / window.offsetWidth;
      setHoles(
        targets.map((target) => {
          const box = target.getBoundingClientRect();
          return {
            x: (box.left - origin.left) / scale,
            y: (box.top - origin.top) / scale,
            width: box.width / scale,
            height: box.height / scale,
          };
        }),
      );
    });
    for (const target of targets) observer.observe(target);
    observer.observe(window);
    return () => observer.disconnect();
  }, [frame, parts, shown, variant]);

  // Without its sidebar, the window can shrink to the stage and show its parts whole.
  const room = hidesSidebar(scene) && area ? area.width / appScale : Infinity;
  const size = useMemo(
    () => ({ width: Math.min(sizes[variant].width, room), height: sizes[variant].height }),
    [variant, room],
  );

  return { area, variant, size, holes };
}
