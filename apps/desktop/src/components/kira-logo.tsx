/** The outline of the mark, within the square of the logo. */
const MARK = "M243 173H416V360L607 173H782L511 446L759 704H569L416 548V695L243 867Z";

/** Kira's mark, in the theme's colors. */
export function KiraLogo({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 1024 1024" className={className} aria-hidden="true">
      <rect width="1024" height="1024" rx="224" className="fill-card" />
      <path className="fill-foreground" d={MARK} />
    </svg>
  );
}

/** Kira's mark alone, without its tile, in the color of the text. */
export function KiraMark({ className }: { className?: string }) {
  return (
    <svg viewBox="243 173 539 694" className={className} aria-hidden="true">
      <path className="fill-current" d={MARK} />
    </svg>
  );
}
