"use client";

import type { RefObject } from "react";
import { useEffect, useRef } from "react";

import {
  createGranite,
  type Granite,
  type GraniteLayout,
  type GraniteLight,
} from "#lib/granite/renderer";

/**
 * A granite slab whose light follows the pointer, or stays on the mark. `layout` and `light` must be
 * stable across renders.
 */
export function GraniteCanvas({
  layout,
  light,
  graniteRef,
  className,
}: {
  layout: GraniteLayout;
  /** Where the light rests until the pointer moves it; `"mark"` ignores the pointer. */
  light: GraniteLight;
  /** Receives the renderer, for whoever animates it. */
  graniteRef?: RefObject<Granite | null>;
  className?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (!canvas.current) return;
    const renderer = createGranite(canvas.current, layout, light);
    if (!renderer) return;
    if (graniteRef) graniteRef.current = renderer;

    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const follow = (event: PointerEvent) => {
      if (event.pointerType !== "touch") renderer.setLight(event.clientX, event.clientY);
    };
    if (!calm && light !== "mark")
      window.addEventListener("pointermove", follow, { passive: true });

    return () => {
      window.removeEventListener("pointermove", follow);
      renderer.destroy();
      if (graniteRef) graniteRef.current = null;
    };
  }, [layout, light, graniteRef]);

  return <canvas ref={canvas} aria-hidden="true" className={className} />;
}
