import { Fragment, memo, useMemo } from "react";

import { heatShades } from "#components/year-heatmap";
import type { WeekHour } from "@kira/ipc";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@kira/ui/components/card";

import { useText } from "../preferences/store";
import { useFormats } from "./format";

const weekdays = Array.from({ length: 7 }, (_, index) => index);
const dayHours = Array.from({ length: 24 }, (_, index) => index);

/** Hours between two labels of the axis. */
const LABEL_EVERY = 6;

/** The turns by day of the week and hour. The time of most use is also written. */
export const WeekHours = memo(function WeekHours({ hours }: { hours: WeekHour[] }) {
  const t = useText();
  const formats = useFormats();
  const turns = useMemo(
    () => new Map(hours.map((item) => [item.weekday * 24 + item.hour, item.turns])),
    [hours],
  );
  const top = hours.reduce<WeekHour | null>(
    (most, item) => (item.turns > (most?.turns ?? 0) ? item : most),
    null,
  );
  const most = top?.turns ?? 0;

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("statistics.hours")}</CardTitle>
        {top && (
          <CardDescription className="text-xs">
            {t("statistics.hours.top", {
              day: formats.weekday(top.weekday),
              hour: formats.hour(top.hour),
            })}
          </CardDescription>
        )}
      </CardHeader>
      <CardContent>
        <figure
          aria-label={t("statistics.hours")}
          className="grid grid-cols-[auto_repeat(24,minmax(0,1fr))] items-center gap-0.5 text-2xs text-muted-foreground"
        >
          {weekdays.map((weekday) => (
            <Fragment key={weekday}>
              <span className="pr-1.5">{formats.shortWeekday(weekday)}</span>
              {dayHours.map((hour) => {
                const count = turns.get(weekday * 24 + hour) ?? 0;
                const level = most > 0 ? Math.ceil((count / most) * (heatShades.length - 1)) : 0;
                return (
                  <span
                    key={hour}
                    title={t("statistics.hours.cell", {
                      day: formats.weekday(weekday),
                      hour: formats.hour(hour),
                      count: formats.number(count),
                    })}
                    className={`h-4 rounded-[2px] ${heatShades[level] ?? heatShades[0]}`}
                  />
                );
              })}
            </Fragment>
          ))}
          <span />
          {dayHours
            .filter((hour) => hour % LABEL_EVERY === 0)
            .map((hour) => (
              <span key={hour} className="col-span-6 pt-1 whitespace-nowrap">
                {formats.hour(hour)}
              </span>
            ))}
        </figure>
      </CardContent>
    </Card>
  );
});
