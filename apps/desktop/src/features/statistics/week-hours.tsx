import { Fragment, memo, useCallback, useMemo } from "react";

import { HeatGrid, TOP_LEVEL } from "#components/heat-grid";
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
import { SpentDetail } from "./spent-detail";

const HOURS = 24;

const weekdays = Array.from({ length: 7 }, (_, index) => index);
const dayHours = Array.from({ length: HOURS }, (_, index) => index);

/** Hours between two labels of the axis. */
const LABEL_EVERY = 6;

/** The turns by day of the week and hour. The time of most use is also written. */
export const WeekHours = memo(function WeekHours({ hours }: { hours: WeekHour[] }) {
  const t = useText();
  const formats = useFormats();
  /** By the place of their cell, day after day. */
  const used = useMemo(
    () => new Map(hours.map((item) => [item.weekday * HOURS + item.hour, item])),
    [hours],
  );
  const top = hours.reduce<WeekHour | null>(
    (most, item) => (item.spent.turns > (most?.spent.turns ?? 0) ? item : most),
    null,
  );
  const most = top?.spent.turns ?? 0;
  const detailOf = useCallback(
    (index: number) => {
      const item = used.get(index);
      const day = formats.weekday(Math.floor(index / HOURS));
      return (
        <SpentDetail
          title={`${day}, ${formats.hour(index % HOURS)}`}
          spent={item?.spent}
          workedMs={item?.workedMs ?? 0}
        />
      );
    },
    [used, formats],
  );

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
        <HeatGrid
          label={t("statistics.hours")}
          className="grid grid-cols-[auto_repeat(24,minmax(0,1fr))] items-center gap-0.5 text-2xs text-muted-foreground"
          cellClassName="h-4"
          count={weekdays.length * HOURS}
          down={HOURS}
          right={1}
          detailOf={detailOf}
        >
          {(cell) => (
            <>
              {weekdays.map((weekday) => (
                <Fragment key={weekday}>
                  <span className="pr-1.5">{formats.shortWeekday(weekday)}</span>
                  {dayHours.map((hour) => {
                    const index = weekday * HOURS + hour;
                    const turns = used.get(index)?.spent.turns ?? 0;
                    return cell(index, most > 0 ? Math.ceil((turns / most) * TOP_LEVEL) : 0);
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
            </>
          )}
        </HeatGrid>
      </CardContent>
    </Card>
  );
});
