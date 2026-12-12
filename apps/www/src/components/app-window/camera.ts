/** Where the window goes in a stage smaller than it, so the described parts are in view. */

export type Box = { x: number; y: number; width: number; height: number };

/** Room kept around the parts, so their ring is not cut at the edge of the stage. */
const breathing = 14;

/**
 * One axis: a window that fits is centred. A larger one centres the span from `from` to `to`, or
 * starts at it when the span does not fit either, without ever leaving the stage uncovered.
 */
function axis(stage: number, size: number, from: number, to: number, scale: number) {
  if (size * scale <= stage) return (stage - size * scale) / 2;
  const centred =
    (to - from) * scale > stage ? -from * scale : stage / 2 - ((from + to) / 2) * scale;
  return Math.min(0, Math.max(stage - size * scale, centred));
}

/** The part of the stage that the window, placed at `offset`, covers. */
export function cropWindow(
  stage: { width: number; height: number },
  size: { width: number; height: number },
  offset: { x: number; y: number },
  scale: number,
) {
  const left = Math.max(0, offset.x);
  const top = Math.max(0, offset.y);
  return {
    left,
    top,
    width: Math.min(stage.width, offset.x + size.width * scale) - left,
    height: Math.min(stage.height, offset.y + size.height * scale) - top,
  };
}

/** The ring around `hole`, `margin` away from it but never outside the window, which would cut it. */
export function ringAround(hole: Box, size: { width: number; height: number }, margin: number) {
  const x = Math.max(2, hole.x - margin);
  const y = Math.max(2, hole.y - margin);
  return {
    x,
    y,
    width: Math.min(size.width - 2, hole.x + hole.width + margin) - x,
    height: Math.min(size.height - 2, hole.y + hole.height + margin) - y,
  };
}

/** The offset of a window of `size`, drawn at `scale`, whose `holes` are in its own pixels. */
export function placeWindow(
  stage: { width: number; height: number },
  size: { width: number; height: number },
  holes: Box[],
  scale: number,
) {
  const left = Math.min(...holes.map((hole) => hole.x)) - breathing;
  const top = Math.min(...holes.map((hole) => hole.y)) - breathing;
  const right = Math.max(...holes.map((hole) => hole.x + hole.width)) + breathing;
  const bottom = Math.max(...holes.map((hole) => hole.y + hole.height)) + breathing;
  return {
    x: axis(stage.width, size.width, left, right, scale),
    y: axis(stage.height, size.height, top, bottom, scale),
  };
}

/**
 * A mask that fades both sides of the shown window into the background. Each fade stops before the
 * rings, so what is pointed out stays solid. `rings` are relative to the shown window, `width` wide.
 */
export function edgeFade(width: number, rings: { left: number; right: number }[]) {
  const reach = width * 0.35;
  const from = Math.max(0, Math.min(reach, ...rings.map((ring) => ring.left)));
  const to = Math.min(width, Math.max(width - reach, ...rings.map((ring) => ring.right)));
  return `linear-gradient(to right, transparent, black ${from}px, black ${to}px, transparent)`;
}
