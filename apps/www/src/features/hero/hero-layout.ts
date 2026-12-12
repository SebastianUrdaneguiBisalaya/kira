import type { GraniteLayout } from "#lib/granite/renderer";

/** Beside the headline on a wide screen, above it on a narrow one. */
export const heroLayout: GraniteLayout = (width, height) =>
  width > 820
    ? {
        x: width * 0.765,
        y: height * 0.465,
        scale: (height * 0.84) / 694,
        bevel: Math.max(10, height * 0.02),
        brightness: 1,
      }
    : {
        x: width * 0.6,
        y: height * 0.215,
        scale: (height * 0.35) / 694,
        bevel: 7,
        brightness: 0.8,
      };
