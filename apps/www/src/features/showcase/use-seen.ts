import type { RefObject } from "react";
import { useEffect, useState } from "react";

/** Whether `element` has filled half of the viewport at least once. */
export function useSeen(element: RefObject<HTMLElement | null>) {
  const [seen, setSeen] = useState(false);

  useEffect(() => {
    const node = element.current;
    if (!node) return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        setSeen(true);
        observer.disconnect();
      },
      { rootMargin: "0px 0px -50% 0px" },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [element]);

  return seen;
}
