import type { Spent } from "@kira/ipc";

import { useText } from "../preferences/store";
import { tokensOf, useFormats } from "./format";

/** What the tooltip of a day or an hour says: its turns and what they spent. */
export function SpentDetail({
  title,
  spent,
  workedMs,
}: {
  title: string;
  /** Nothing if it had no use. */
  spent: Spent | undefined;
  workedMs: number;
}) {
  const t = useText();
  const formats = useFormats();
  if (!spent || spent.turns === 0) {
    return (
      <div className="flex flex-col gap-1">
        <p className="font-medium first-letter:uppercase">{title}</p>
        <p className="opacity-70">{t("statistics.none")}</p>
      </div>
    );
  }
  const rows = [
    { label: t("statistics.turns"), value: formats.number(spent.turns) },
    { label: t("statistics.tokens"), value: formats.compact(tokensOf(spent.usage)) },
    // Left out when no agent reported one.
    ...(spent.usage.costUsd === null
      ? []
      : [{ label: t("statistics.cost"), value: formats.cost(spent.usage.costUsd) }]),
    { label: t("statistics.worked"), value: formats.duration(workedMs) },
  ];
  return (
    <div className="flex flex-col gap-1">
      <p className="font-medium first-letter:uppercase">{title}</p>
      <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-0.5">
        {rows.map((row) => (
          <div key={row.label} className="contents">
            <dt className="opacity-70">{row.label}</dt>
            <dd className="text-right font-medium tabular-nums">{row.value}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
