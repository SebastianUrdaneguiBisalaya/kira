import type { RefObject } from "react";
import { useEffect, useState } from "react";

/**
 * The layouts of the app window, widest first. `from` is the room needed for one and `width` the
 * narrowest it is drawn at, in the app's real pixels. The panel goes first, then the sidebar: a
 * phone gets the conversation alone.
 */
const layouts = [
  { variant: "full", from: 960, width: 1240 },
  { variant: "compact", from: 620, width: 900 },
  { variant: "narrow", from: 0, width: 390 },
] as const;

export type WindowVariant = (typeof layouts)[number]["variant"];

export type Fit = { variant: WindowVariant; width: number; height: number; scale: number };

/** The app's "small" font size: every size in it is in `rem`, so the whole window follows it. */
export const appScale = 0.9;

/**
 * Fits the app window in its box, which it fills. It is never drawn above its real size: a box
 * narrower than the layout scales it down. `null` until the box is measured.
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
      const scale = Math.min(1, clientWidth / layout.width);
      setFit({
        variant: layout.variant,
        width: clientWidth / scale,
        height: clientHeight / scale,
        scale,
      });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [box]);

  return fit;
}
