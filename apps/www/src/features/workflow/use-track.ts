import type { RefObject } from "react";
import { useEffect, useState } from "react";

import type { Track } from "./graph-geometry";

/** The size of the graph's track, `null` until it is measured. */
export function useTrack(element: RefObject<HTMLElement | null>): Track | null {
  const [track, setTrack] = useState<Track | null>(null);

  useEffect(() => {
    const node = element.current;
    if (!node) return;
    const observer = new ResizeObserver(() =>
      setTrack({
        width: node.clientWidth,
        height: node.clientHeight,
        narrow: window.innerWidth <= 820,
      }),
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [element]);

  return track;
}
