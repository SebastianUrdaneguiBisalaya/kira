"use client";

import type { RefObject } from "react";
import { useEffect, useRef } from "react";

import { createGranite, type Granite, type GraniteLayout } from "#lib/granite/renderer";

/** A granite slab whose light follows the pointer. `layout` must be stable across renders. */
export function GraniteCanvas({
  layout,
  graniteRef,
  className,
}: {
  layout: GraniteLayout;
  /** Receives the renderer, for whoever animates it. */
  graniteRef?: RefObject<Granite | null>;
  className?: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (!canvas.current) return;
    const renderer = createGranite(canvas.current, layout);
    if (!renderer) return;
    if (graniteRef) graniteRef.current = renderer;

    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const follow = (event: PointerEvent) => {
      if (event.pointerType !== "touch") renderer.setLight(event.clientX, event.clientY);
    };
    if (!calm) window.addEventListener("pointermove", follow, { passive: true });

    return () => {
      window.removeEventListener("pointermove", follow);
      renderer.destroy();
      if (graniteRef) graniteRef.current = null;
    };
  }, [layout, graniteRef]);

  return <canvas ref={canvas} aria-hidden="true" className={className} />;
}
