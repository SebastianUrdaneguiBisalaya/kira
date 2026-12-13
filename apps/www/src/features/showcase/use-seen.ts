import type { RefObject } from "react";
import { useEffect, useState } from "react";

/**
 * Whether `element` has been scrolled into view at least once: up to half of the viewport when it
 * fills a screen beside its app, and sooner when stacked, so its words are not waited for.
 */
export function useSeen(element: RefObject<HTMLElement | null>) {
  const [seen, setSeen] = useState(false);

  useEffect(() => {
    const node = element.current;
    if (!node) return;
    const wide = window.matchMedia("(min-width: 900px)").matches;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        setSeen(true);
        observer.disconnect();
      },
      { rootMargin: `0px 0px -${wide ? 50 : 15}% 0px` },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [element]);

  return seen;
}
