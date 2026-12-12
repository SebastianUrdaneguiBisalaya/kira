import type { RefObject } from "react";
import { useEffect, useState } from "react";

/**
 * The layouts of the app window, widest first. `from` is the room needed for one; `width` and
 * `height` are the smallest it is drawn at, in the app's real pixels, and give its proportions.
 * A computer screen is 16:10; a phone gets an upright window with the conversation alone.
 */
const layouts = [
  { variant: "full", from: 960, width: 960, height: 600 },
  { variant: "compact", from: 620, width: 960, height: 600 },
  { variant: "narrow", from: 0, width: 390, height: 640 },
] as const;

export type WindowVariant = (typeof layouts)[number]["variant"];

export type Fit = { variant: WindowVariant; width: number; height: number; scale: number };

/** The app's "small" font size: every size in it is in `rem`, so the whole window follows it. */
export const appScale = 0.9;

/**
 * Fits the app window in its box without changing its proportions. It is never drawn above
 * `appScale`, so its text matches the app: a larger box makes a larger window, and a box below the layout's
 * smallest size scales it down. `null` until the box is measured.
 */
export function useFitScale(box: RefObject<HTMLElement | null>): Fit | null {
  const [fit, setFit] = useState<Fit | null>(null);

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    // Fires once on observe, so there is no separate first measure.
    const observer = new ResizeObserver(() => {
      const { clientWidth, clientHeight } = element;
      const layout = layouts.find(({ from }) => clientWidth >= from);
      if (!layout || !clientHeight) return;
      const ratio = layout.width / layout.height;
      const fitted = Math.min(clientWidth, clientHeight * ratio);
      const scale = Math.min(appScale, fitted / layout.width);
      const width = fitted / scale;
      setFit({ variant: layout.variant, width, height: width / ratio, scale });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [box]);

  return fit;
}
