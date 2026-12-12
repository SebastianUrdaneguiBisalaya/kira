import type { RefObject } from "react";
import { useEffect } from "react";

import type { Granite } from "#lib/granite/renderer";
import { gsap } from "#lib/gsap";

/** Scrolling pins the hero and takes the view through the mark, onto what is behind it. */
export function useHeroZoom(
  section: RefObject<HTMLElement | null>,
  granite: RefObject<Granite | null>,
) {
  useEffect(() => {
    const media = gsap.matchMedia(section);
    media.add("(prefers-reduced-motion: no-preference)", () => {
      const view = { cut: 0, depth: 0 };
      const timeline = gsap.timeline({
        defaults: { ease: "none" },
        onUpdate: () =>
          granite.current?.setView({
            cut: view.cut,
            zoom: 26 ** view.depth,
            pan: 1 - (1 - Math.min(1, view.depth * 2)) ** 2,
          }),
        scrollTrigger: {
          trigger: section.current,
          start: "top top",
          end: "+=190%",
          pin: true,
          scrub: 0.5,
        },
      });
      timeline
        .to("[data-hero=copy]", { autoAlpha: 0, y: -50, duration: 0.2 }, 0.02)
        // Behind the slab, and only seen once the mark opens.
        .fromTo("[data-hero=reveal]", { opacity: 0 }, { opacity: 1, duration: 0.02 }, 0.02)
        .to(view, { cut: 1, duration: 0.22 }, 0.04)
        .to(view, { depth: 1, duration: 0.72, ease: "power1.in" }, 0.1)
        // Opacity only: hiding the canvas would let the browser drop its frame.
        .to("[data-hero=slab]", { opacity: 0, duration: 0.06 }, 0.8)
        .to({}, { duration: 0.1 });
    });
    return () => media.revert();
  }, [section, granite]);
}
