import type { ReactNode } from "react";

/** A titled block of the panel. */
export function PanelSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2 border-b p-3 last:border-b-0">
      <h2 className="font-heading text-xs font-semibold text-muted-foreground">{title}</h2>
      {children}
    </section>
  );
}
