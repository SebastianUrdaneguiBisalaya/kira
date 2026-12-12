import type { GraniteLayout } from "#lib/granite/renderer";

/** Beside the headline on a wide screen, centred in the room above it on a narrow one. */
export const heroLayout: GraniteLayout = (width, height) => {
  if (width > 820) {
    return {
      x: width * 0.765,
      y: height * 0.465,
      scale: (height * 0.84) / 694,
      bevel: Math.max(10, height * 0.02),
      brightness: 1,
    };
  }
  // Read from the page, as the height of the words depends on how their lines break.
  const room = document.querySelector<HTMLElement>("#top h1")?.offsetTop ?? height * 0.43;
  return {
    x: width * 0.6,
    y: room / 2,
    scale: Math.min(height * 0.35, room * 0.72) / 694,
    bevel: 7,
    brightness: 0.8,
  };
};
