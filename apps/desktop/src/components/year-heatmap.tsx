import { useMemo } from "react";

/** Colors by level, from none to the most: theme tokens, so both themes and the chosen palette get their own shades. */
export const heatShades = ["bg-muted", "bg-heat/25", "bg-heat/50", "bg-heat/75", "bg-heat"];

/** The weekday of a `YYYY-MM-DD` date, 0 for Sunday. */
const weekday = (date: string) => new Date(`${date}T00:00:00Z`).getUTCDay();

/**
 * Days as a grid of weeks, oldest on the left, like GitHub's. The first week starts on the day of
 * the week the days start on.
 */
export function YearHeatmap<Day extends { date: string; level: number }>({
  label,
  days,
  titleOf,
}: {
  label: string;
  /** Every day in a row, oldest first. */
  days: Day[];
  titleOf: (day: Day) => string;
}) {
  const first = days[0];
  const padding = first ? weekday(first.date) : 0;
  const blanks = useMemo(() => Array.from({ length: padding }, (_, index) => index), [padding]);
  return (
    <figure aria-label={label} className="grid auto-cols-fr grid-flow-col grid-rows-7 gap-px">
      {blanks.map((index) => (
        <span key={`blank-${index}`} className="aspect-square" />
      ))}
      {days.map((day) => (
        <span
          key={day.date}
          title={titleOf(day)}
          className={`aspect-square rounded-[2px] ${heatShades[day.level] ?? heatShades[0]}`}
        />
      ))}
    </figure>
  );
}
