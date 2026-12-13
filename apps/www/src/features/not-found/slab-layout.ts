import type { GraniteLayout } from "#lib/granite/renderer";

/** The mark, centred and dim so the message reads over it. */
export const slabLayout: GraniteLayout = (width, height) => ({
  x: width / 2,
  y: height / 2,
  scale: Math.min(height * 0.84, width * 0.9) / 694,
  bevel: Math.max(10, height * 0.02),
  brightness: 0.5,
  maxRatio: 1,
});

export const slabLight = { x: 0.5, y: 0.12 };
