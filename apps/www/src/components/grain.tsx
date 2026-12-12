"use client";

import { useEffect, useRef } from "react";

const SIZE = 360;

/** Irregular flecks, the same on every visit, repeating without a seam. */
function speckle(context: CanvasRenderingContext2D) {
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const flecks = (count: number, colour: string, min: number, spread: number) => {
    context.fillStyle = colour;
    for (let fleck = 0; fleck < count; fleck++) {
      const x = random() * SIZE;
      const y = random() * SIZE;
      const radius = min + random() * spread;
      const corners = 3 + Math.floor(random() * 3);
      const turn = random() * 6;
      // Drawn again a tile away, so a fleck cut by an edge comes back on the other side.
      for (const dx of [0, -SIZE]) {
        for (const dy of [0, -SIZE]) {
          context.beginPath();
          for (let corner = 0; corner < corners; corner++) {
            const angle = turn + (corner / corners) * Math.PI * 2;
            context.lineTo(
              x + (dx && x > SIZE - 20 ? dx : 0) + Math.cos(angle) * radius,
              y + (dy && y > SIZE - 20 ? dy : 0) + Math.sin(angle) * radius,
            );
          }
          context.fill();
        }
      }
    }
  };
  flecks(2600, "rgba(0,0,0,.13)", 0.5, 1.2);
  flecks(1500, "rgba(255,255,255,.022)", 0.5, 1.1);
  flecks(260, "rgba(238,185,168,.06)", 0.5, 0.9);
  flecks(260, "rgba(255,255,255,.06)", 0.3, 0.4);
}

/** The speckle of granite over a flat section. Its parent has to be positioned. */
export function Grain() {
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const tile = document.createElement("canvas");
    tile.width = SIZE;
    tile.height = SIZE;
    const context = tile.getContext("2d");
    if (!context || !layer.current) return;
    speckle(context);
    layer.current.style.backgroundImage = `url(${tile.toDataURL()})`;
  }, []);

  return <div ref={layer} aria-hidden="true" className="pointer-events-none absolute inset-0" />;
}
