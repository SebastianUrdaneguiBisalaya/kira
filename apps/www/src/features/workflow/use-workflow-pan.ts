"use client";

import type { RefObject } from "react";
import { useEffect, useRef } from "react";

import { gsap } from "#lib/gsap";

import type { Track } from "./graph-geometry";

/** Shows what is left of the drawing head: dots, labels, the drawn part of each line, steps. */
function paint(track: HTMLElement, progress: number) {
  const start = window.innerWidth * 0.72;
  const head = start + progress * (track.offsetWidth - start);
  for (const element of track.querySelectorAll<SVGElement>("[data-x]")) {
    element.style.opacity = Number(element.dataset.x) <= head - 50 ? "1" : "0";
  }
  for (const line of track.querySelectorAll<SVGPathElement>("[data-line]")) {
    const box = line.getBBox();
    const drawn = Math.max(0, Math.min(1, (head - box.x) / box.width));
    line.style.strokeDasharray = "1 1";
    line.style.strokeDashoffset = String(1 - drawn);
  }
  for (const step of track.querySelectorAll<HTMLElement>("[data-step]")) {
    step.style.opacity = step.offsetLeft < head - 60 ? "1" : "0";
  }
}

/** Returns the track to its whole drawing, for when it is scrolled by hand. */
function reset(track: HTMLElement) {
  for (const element of track.querySelectorAll<HTMLElement>("[data-x], [data-line], [data-step]")) {
    element.style.opacity = "";
    element.style.strokeDasharray = "";
    element.style.strokeDashoffset = "";
  }
}

/**
 * On a wide screen the section is pinned and vertical scrolling pans the graph sideways while its
 * lines are drawn. Narrow screens and reduced motion scroll it natively, fully drawn.
 */
export function useWorkflowPan(
  section: RefObject<HTMLElement | null>,
  track: RefObject<HTMLElement | null>,
  size: Track | null,
) {
  /** How far the pan is, or `null` while the section is not pinned. */
  const progress = useRef<number | null>(null);

  useEffect(() => {
    const element = track.current;
    if (!element) return;
    const media = gsap.matchMedia();
    media.add("(min-width: 821px) and (prefers-reduced-motion: no-preference)", () => {
      const distance = () => element.offsetWidth - window.innerWidth;
      const draw = (value: number) => {
        progress.current = value;
        paint(element, value);
      };
      gsap.to(element, {
        x: () => -distance(),
        ease: "none",
        scrollTrigger: {
          trigger: section.current,
          start: "top top",
          end: () => `+=${distance()}`,
          pin: true,
          scrub: 0.5,
          invalidateOnRefresh: true,
          onUpdate: (self) => draw(self.progress),
          onRefresh: (self) => draw(self.progress),
        },
      });
      return () => {
        progress.current = null;
        reset(element);
      };
    });
    return () => media.revert();
  }, [section, track]);

  // A new size draws new elements, which have not been painted yet.
  useEffect(() => {
    if (size && track.current && progress.current !== null) paint(track.current, progress.current);
  }, [track, size]);
}
