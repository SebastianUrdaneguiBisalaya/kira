import { useCallback, useMemo } from "react";
import type { ReactNode } from "react";

import { HeatGrid } from "#components/heat-grid";

/** The weekday of a `YYYY-MM-DD` date, 0 for Sunday. */
const weekday = (date: string) => new Date(`${date}T00:00:00Z`).getUTCDay();

/**
 * Days as a grid of weeks, oldest on the left, like GitHub's. The first week starts on the day of
 * the week the days start on.
 */
export function YearHeatmap<Day extends { date: string; level: number }>({
  label,
  days,
  detailOf,
}: {
  label: string;
  /** Every day in a row, oldest first. */
  days: Day[];
  /** What the tooltip says of a day. */
  detailOf: (day: Day) => ReactNode;
}) {
  const first = days[0];
  const padding = first ? weekday(first.date) : 0;
  const blanks = useMemo(() => Array.from({ length: padding }, (_, index) => index), [padding]);
  const detailAt = useCallback(
    (index: number) => {
      const day = days[index];
      return day && detailOf(day);
    },
    [days, detailOf],
  );
  return (
    <HeatGrid
      label={label}
      className="grid auto-cols-fr grid-flow-col grid-rows-7 gap-px"
      cellClassName="aspect-square"
      count={days.length}
      down={1}
      right={7}
      detailOf={detailAt}
    >
      {(cell) => (
        <>
          {blanks.map((index) => (
            <span key={`blank-${index}`} className="aspect-square" />
          ))}
          {days.map((day, index) => cell(index, day.level))}
        </>
      )}
    </HeatGrid>
  );
}
