"use client";

import type { RefObject } from "react";
import { useEffect } from "react";

import { gsap } from "#lib/gsap";

const content = (pane: HTMLElement) => pane.querySelectorAll("[data-pane-content]");

/**
 * Pins the section and cuts each pane in over the one before, along the angle of the mark. With
 * reduced motion the panes follow each other down the page.
 */
export function usePaneWipe(section: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const media = gsap.matchMedia();
    media.add("(prefers-reduced-motion: no-preference)", () => {
      const panes = gsap.utils.toArray<HTMLElement>("[data-pane]", section.current);
      const timeline = gsap.timeline({
        defaults: { ease: "none" },
        scrollTrigger: {
          trigger: section.current,
          start: "top top",
          end: () => `+=${(panes.length - 1) * 115}%`,
          pin: true,
          scrub: 0.4,
        },
      });
      const tilt = window.innerWidth > 820 ? 46 : 16;
      panes.slice(1).forEach((pane, index) => {
        const at = index * 1.5 + 0.35;
        const before = panes[index];
        timeline
          .fromTo(
            pane,
            { clipPath: `polygon(0% ${100 + tilt}%, 100% 100%, 100% 100%, 0% ${100 + tilt}%)` },
            {
              clipPath: `polygon(0% 0%, 100% ${-tilt}%, 100% 100%, 0% ${100 + tilt}%)`,
              duration: 1,
            },
            at,
          )
          .fromTo(content(pane), { y: 90 }, { y: 0, duration: 1 }, at);
        if (before) timeline.to(content(before), { y: -70, duration: 1 }, at);
      });
      timeline.to({}, { duration: 0.35 });
    });
    return () => media.revert();
  }, [section]);
}
