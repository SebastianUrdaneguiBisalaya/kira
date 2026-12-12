"use client";

import { useId, useMemo, useRef } from "react";

import { appScale } from "#hooks/use-fit-scale";
import { cn } from "@kira/ui/lib/utils";

import { cropWindow, placeWindow, ringAround } from "./camera";
import { useSpotlight } from "./use-spotlight";
import { WindowFrame } from "./window-frame";

/** How far the ring stands from the part it surrounds. */
const margin = 4;

/**
 * The app window at the app's real size, framed on `parts`, with everything else dimmed. `parts`
 * are `data-part` names and have to be a stable array.
 */
export function AppSpotlight({ parts, label }: { parts: readonly string[]; label: string }) {
  const stage = useRef<HTMLElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const mask = useId();
  const { area, variant, size, holes } = useSpotlight(stage, frame, parts);
  const offset = useMemo(
    () => area && holes.length > 0 && placeWindow(area, size, holes, appScale),
    [area, size, holes],
  );
  // The window is clipped to what shows of it, so a cut edge keeps the rounded corners.
  const crop = area && offset ? cropWindow(area, size, offset, appScale) : null;
  const rings = useMemo(() => holes.map((hole) => ringAround(hole, size, margin)), [holes, size]);

  return (
    <figure ref={stage} aria-label={label} className="relative m-0 size-full overflow-hidden">
      {area && (
        <div
          className={cn("absolute overflow-hidden rounded-xl", crop && "ring-1 ring-white/10")}
          style={crop ?? { inset: 0 }}
        >
          <WindowFrame
            variant={variant}
            frameRef={frame}
            style={{
              width: size.width,
              height: size.height,
              visibility: offset ? "visible" : "hidden",
              transform:
                offset && crop
                  ? `translate(${offset.x - crop.left}px, ${offset.y - crop.top}px) scale(${appScale})`
                  : `scale(${appScale})`,
            }}
          >
            <svg aria-hidden="true" className="pointer-events-none absolute inset-0 size-full">
              <mask id={mask}>
                <rect width="100%" height="100%" fill="white" />
                {rings.map((ring, index) => (
                  <rect key={parts[index]} {...ring} rx={12} fill="black" />
                ))}
              </mask>
              <rect width="100%" height="100%" fill="#000" opacity={0.62} mask={`url(#${mask})`} />
              {rings.map((ring, index) => (
                <rect
                  key={parts[index]}
                  {...ring}
                  rx={12}
                  fill="none"
                  strokeWidth={2}
                  className="stroke-(--spot)"
                />
              ))}
            </svg>
          </WindowFrame>
        </div>
      )}
    </figure>
  );
}
