/** The pieces every settings section is made of: a titled list of rows, each with its control. */
import type { ReactNode } from "react";

import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@kira/ui/components/item";

/** A section's title and its rows. */
export function SettingsSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="font-heading text-sm font-semibold">{title}</h3>
      <div className="flex flex-col">{children}</div>
    </section>
  );
}

/** One setting: what it is on the left, its control on the right, a line above all but the first. */
export function SettingRow({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children?: ReactNode;
}) {
  return (
    <Item className="rounded-none border-t-border px-0 py-3.5 first:border-t-transparent">
      <ItemContent>
        <ItemTitle>{title}</ItemTitle>
        {description && <ItemDescription className="text-xs">{description}</ItemDescription>}
      </ItemContent>
      {children && <ItemActions>{children}</ItemActions>}
    </Item>
  );
}
