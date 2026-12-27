import { memo, useCallback } from "react";

import { YearHeatmap } from "#components/year-heatmap";
import type { ContributionDay, Contributions } from "@kira/ipc";
import { Skeleton } from "@kira/ui/components/skeleton";

import { useText } from "../preferences/store";

/** The user's GitHub contributions of the last year, by day. */
export const ContributionHeatmap = memo(function ContributionHeatmap({
  contributions,
}: {
  contributions: Contributions;
}) {
  const t = useText();
  const label = t("profile.contributions", { count: contributions.total });
  const detailOf = useCallback(
    (day: ContributionDay) => t("profile.day", { count: day.count, date: day.date }),
    [t],
  );
  return (
    <div className="flex flex-col gap-1">
      <p className="text-xs text-muted-foreground">{label}</p>
      <YearHeatmap label={label} days={contributions.days} detailOf={detailOf} />
    </div>
  );
});

/** What the heatmap looks like while the year is read: the same text line and grid, as blocks. */
export function ContributionSkeleton() {
  return (
    <div className="flex flex-col gap-1" aria-hidden="true">
      <Skeleton className="h-4 w-48" />
      <Skeleton className="aspect-[53/7] w-full" />
    </div>
  );
}
