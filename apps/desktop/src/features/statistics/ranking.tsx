import type { ReactNode } from "react";

import { Card, CardContent, CardHeader, CardTitle } from "@kira/ui/components/card";
import { Progress } from "@kira/ui/components/progress";

import { useText } from "../preferences/store";
import { useFormats } from "./format";

export interface RankingRow {
  id: string;
  icon?: ReactNode;
  label: string;
  /** Shown on hover, when the label does not say it all. */
  detail?: string;
  /** What the bar measures. */
  amount: number;
  /** The amount as the reader sees it. */
  value: string;
  /** A second figure, next to it. */
  extra?: string;
}

/** Rows with a bar each, as long as its part of all of them. */
export function Ranking({
  title,
  rows,
  empty,
}: {
  title: string;
  rows: RankingRow[];
  /** What to say without rows. */
  empty?: string;
}) {
  const t = useText();
  const formats = useFormats();
  const total = rows.reduce((sum, row) => sum + row.amount, 0);
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
      </CardHeader>
      <CardContent>
        {rows.length === 0 ? (
          <p className="text-xs text-muted-foreground">{empty}</p>
        ) : (
          <ul className="flex flex-col gap-3 text-xs">
            {rows.map((row) => {
              const share = total > 0 ? row.amount / total : 0;
              return (
                <li key={row.id} className="flex flex-col gap-1.5" title={row.detail}>
                  <p className="flex items-center gap-1.5 [&_svg]:size-3.5 [&_svg]:shrink-0">
                    {row.icon}
                    <span className="min-w-0 flex-1 truncate">{row.label}</span>
                    {row.extra && <span className="text-muted-foreground">{row.extra}</span>}
                    <span className="font-medium tabular-nums">{row.value}</span>
                  </p>
                  <Progress
                    value={share * 100}
                    aria-label={t("statistics.share", {
                      label: row.label,
                      percent: formats.percent(share),
                    })}
                  />
                </li>
              );
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}
