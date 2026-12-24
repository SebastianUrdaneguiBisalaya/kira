"use client";

import { useId, useMemo, useRef } from "react";

import { appScale } from "#hooks/use-fit-scale";
import { cn } from "@kira/ui/lib/utils";

import { cropWindow, edgeFade, placeWindow, ringAround } from "./camera";
import { useSpotlight } from "./use-spotlight";
import { WindowFrame } from "./window-frame";
import type { Scene } from "./window-frame";

/** How far the ring stands from the part it surrounds. */
const margin = 4;

/**
 * The app window at the app's real size, framed on `parts`, with everything else dimmed. `parts`
 * are `data-part` names and have to be a stable array. It starts fully lit and dims once
 * `focused`. On a wide screen its sides melt into the background.
 */
export function AppSpotlight({
  scene,
  parts,
  label,
  focused,
}: {
  scene?: Scene;
  parts: readonly string[];
  label: string;
  focused: boolean;
}) {
  const stage = useRef<HTMLElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const mask = useId();
  const { area, variant, size, holes } = useSpotlight(stage, frame, parts, scene);
  const offset = useMemo(
    () => area && holes.length > 0 && placeWindow(area, size, holes, appScale),
    [area, size, holes],
  );
  // The window is clipped to what shows of it, so a cut edge keeps the rounded corners.
  const crop = area && offset ? cropWindow(area, size, offset, appScale) : null;
  const rings = useMemo(() => holes.map((hole) => ringAround(hole, size, margin)), [holes, size]);

  const fadeMask =
    crop && offset
      ? edgeFade(
          crop.width,
          rings.map((ring) => {
            const left = offset.x - crop.left + ring.x * appScale;
            return { left, right: left + ring.width * appScale };
          }),
        )
      : undefined;

  return (
    <figure ref={stage} aria-label={label} className="relative m-0 size-full overflow-hidden">
      {area && (
        <div
          className={cn(
            "absolute overflow-hidden rounded-xl min-[900px]:[mask-image:var(--fade)]",
            crop && "ring-1 ring-white/10",
          )}
          style={{ ...(crop ?? { inset: 0 }), ["--fade" as string]: fadeMask }}
        >
          <WindowFrame
            variant={variant}
            scene={scene}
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
              <rect
                width="100%"
                height="100%"
                fill="#000"
                mask={`url(#${mask})`}
                className={cn(
                  "motion-safe:transition-opacity motion-safe:delay-500 motion-safe:duration-700",
                  focused ? "opacity-[0.62]" : "opacity-[0.62] motion-safe:opacity-0",
                )}
              />
              {rings.map((ring, index) => (
                <rect
                  key={parts[index]}
                  {...ring}
                  rx={12}
                  fill="none"
                  strokeWidth={2}
                  className={cn(
                    "origin-center stroke-(--spot) [transform-box:fill-box]",
                    "motion-safe:transition-[opacity,scale] motion-safe:delay-500 motion-safe:duration-700 motion-safe:ease-out",
                    !focused && "motion-safe:scale-115 motion-safe:opacity-0",
                  )}
                />
              ))}
            </svg>
          </WindowFrame>
        </div>
      )}
    </figure>
  );
}
