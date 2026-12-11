import { useEffect } from "react";
import type { RefObject } from "react";

/**
 * Calls `loadMore` when the scroll of `scroller` gets within `distance` pixels of its end. It
 * also runs when the scroller or its content change size, so a page that does not fill the
 * scroller brings the next one.
 */
export function useLoadNearEnd(
  scroller: RefObject<HTMLElement | null>,
  hasMore: boolean,
  loadMore: () => void,
  distance = 400,
) {
  useEffect(() => {
    const element = scroller.current;
    if (!element || !hasMore) {
      return undefined;
    }
    const check = () => {
      if (element.scrollHeight - element.scrollTop - element.clientHeight < distance) {
        loadMore();
      }
    };
    const observer = new ResizeObserver(check);
    observer.observe(element);
    if (element.firstElementChild) {
      observer.observe(element.firstElementChild);
    }
    element.addEventListener("scroll", check, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", check);
    };
  }, [scroller, hasMore, loadMore, distance]);
}
