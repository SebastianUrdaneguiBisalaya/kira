import { useEffect, useState } from "react";

import { sections } from "./sections";

/** The section that fills most of the screen. */
export function useCurrentSection() {
  const [current, setCurrent] = useState<string>("top");

  useEffect(() => {
    const update = () => {
      let next = "top";
      for (const { id } of sections) {
        const top = document.getElementById(id)?.getBoundingClientRect().top;
        if (top !== undefined && top < window.innerHeight * 0.5) next = id;
      }
      setCurrent(next);
    };
    update();
    window.addEventListener("scroll", update, { passive: true });
    return () => window.removeEventListener("scroll", update);
  }, []);

  return current;
}
