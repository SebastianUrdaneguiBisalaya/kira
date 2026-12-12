import type { GraniteLayout } from "#lib/granite/renderer";

/** The mark, large and dim behind the downloads. It covers a lot of pixels, so fewer are drawn. */
export const slabLayout: GraniteLayout = (width, height) => ({
  x: width * 0.7,
  y: height * 0.46,
  scale: (height * 1.12) / 694,
  bevel: Math.max(10, window.innerHeight * 0.02),
  brightness: 0.5,
  maxRatio: 1,
});

export const slabLight = { x: 0.35, y: 0.2 };
