import { memo } from "react";

import type { Statistics } from "@kira/ipc";
import { Card, CardContent } from "@kira/ui/components/card";

import { useText } from "../preferences/store";
import { tokensOf, useFormats } from "./format";

/** The figures of the chosen time. What no agent reported is a dash, not a zero. */
export const Totals = memo(function Totals({ spent }: { spent: Statistics }) {
  const t = useText();
  const formats = useFormats();
  const { turns, usage, turnsWithoutCost } = spent.total;
  const figures = [
    { label: t("statistics.turns"), value: formats.number(turns) },
    { label: t("statistics.tokens"), value: formats.compact(tokensOf(usage)) },
    {
      label: t("statistics.cached"),
      value: spent.cachedShare === null ? "—" : formats.percent(spent.cachedShare),
    },
    {
      label: t("statistics.cost"),
      value: usage.costUsd === null ? "—" : formats.cost(usage.costUsd),
      note:
        turnsWithoutCost > 0
          ? t("statistics.cost.missing", { count: formats.number(turnsWithoutCost) })
          : undefined,
    },
    { label: t("statistics.worked"), value: formats.duration(spent.workedMs) },
  ];
  return (
    <Card>
      <CardContent>
        <dl className="grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] gap-4">
          {figures.map((figure) => (
            <div key={figure.label} className="flex flex-col gap-1">
              <dt className="text-xs text-muted-foreground">{figure.label}</dt>
              <dd className="text-xl font-semibold">{figure.value}</dd>
              {figure.note && <dd className="text-2xs text-muted-foreground">{figure.note}</dd>}
            </div>
          ))}
        </dl>
      </CardContent>
    </Card>
  );
});
