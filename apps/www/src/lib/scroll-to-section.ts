/** Scrolls to a section by id. A pinned section is measured by the spacer around it. */
export function scrollToSection(id: string) {
  const element = document.getElementById(id);
  if (!element) return;
  const target = element.parentElement?.classList.contains("pin-spacer")
    ? element.parentElement
    : element;
  const top = id === "top" ? 0 : target.getBoundingClientRect().top + window.scrollY;
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  window.scrollTo({ top, behavior: calm ? "auto" : "smooth" });
}
