/** Kira's mark, in the theme's colors. */
export function KiraLogo({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 1024 1024" className={className} aria-hidden="true">
      <rect width="1024" height="1024" rx="224" className="fill-card" />
      <path
        className="fill-foreground"
        d="M243 173H416V360L607 173H782L511 446L759 704H569L416 548V695L243 867Z"
      />
    </svg>
  );
}
