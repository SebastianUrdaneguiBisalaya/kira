/** The Kira mark, in the current text color. */
export function KiraMark({ className }: { className?: string }) {
  return (
    <svg viewBox="200 150 624 740" aria-hidden="true" className={className}>
      <path
        fill="currentColor"
        d="M243 173H416V360L607 173H782L511 446L759 704H569L416 548V695L243 867Z"
      />
    </svg>
  );
}
