import { memo, useMemo } from "react";

import type { Contributions } from "@kira/ipc";
import { Skeleton } from "@kira/ui/components/skeleton";

import { useText } from "../preferences/store";

/** Colors by level, from none to the most: theme tokens, so both themes and the chosen palette get their own shades. */
const shades = ["bg-muted", "bg-heat/25", "bg-heat/50", "bg-heat/75", "bg-heat"];

/** The weekday of a `YYYY-MM-DD` date, 0 for Sunday. */
const weekday = (date: string) => new Date(`${date}T00:00:00Z`).getUTCDay();

/**
 * The contributions of the year as a grid of weeks, oldest on the left, like GitHub's. The first
 * week starts on the day of the week the year starts on.
 */
export const ContributionHeatmap = memo(function ContributionHeatmap({
  contributions,
}: {
  contributions: Contributions;
}) {
  const t = useText();
  const first = contributions.days[0];
  const padding = first ? weekday(first.date) : 0;
  const blanks = useMemo(() => Array.from({ length: padding }, (_, index) => index), [padding]);

  return (
    <div className="flex flex-col gap-1">
      <p className="text-xs text-muted-foreground">
        {t("profile.contributions", { count: contributions.total })}
      </p>
      <figure
        aria-label={t("profile.contributions", { count: contributions.total })}
        className="grid auto-cols-fr grid-flow-col grid-rows-7 gap-px"
      >
        {blanks.map((index) => (
          <span key={`blank-${index}`} className="aspect-square" />
        ))}
        {contributions.days.map((day) => (
          <span
            key={day.date}
            title={t("profile.day", { count: day.count, date: day.date })}
            className={`aspect-square rounded-[2px] ${shades[day.level] ?? shades[0]}`}
          />
        ))}
      </figure>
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
