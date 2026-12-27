"use client";

import { useEffect, useRef } from "react";

import { createGranite, type GraniteLayout, type GraniteLight } from "#lib/granite/renderer";

/**
 * A granite slab whose light follows the pointer. `layout` and `light` must be stable across renders.
 */
export function GraniteCanvas({
  layout,
  light,
  className,
}: {
  layout: GraniteLayout;
  /** Where the light rests until the pointer moves it. */
  light: GraniteLight;
  className?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (!canvas.current) return;
    const renderer = createGranite(canvas.current, layout, light);
    if (!renderer) return;

    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const follow = (event: PointerEvent) => {
      if (event.pointerType !== "touch") renderer.setLight(event.clientX, event.clientY);
    };
    if (!calm) window.addEventListener("pointermove", follow, { passive: true });

    return () => {
      window.removeEventListener("pointermove", follow);
      renderer.destroy();
    };
  }, [layout, light]);

  return <canvas ref={canvas} aria-hidden="true" className={className} />;
}
