import { getRouteApi } from "@tanstack/react-router";
import { ChartColumnIcon, TriangleAlertIcon } from "lucide-react";
import { memo, useCallback } from "react";
import type { ReactNode } from "react";

import { YearHeatmap } from "#components/year-heatmap";
import type { Activity, ActivityDay } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@kira/ui/components/card";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@kira/ui/components/empty";
import { Skeleton } from "@kira/ui/components/skeleton";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { LimitDetails, useAgentLimits } from "../limits/agent-limits";
import { useText } from "../preferences/store";
import { useFormats } from "./format";
import { ranges } from "./navigation";
import { Rankings } from "./rankings";
import { Totals } from "./totals";
import { UsageChart } from "./usage-chart";
import { useStatistics } from "./use-statistics";
import { WeekHours } from "./week-hours";

const route = getRouteApi("/home/statistics");

/** The turns of the last year by day, and the days in a row with use. */
const ActivityCard = memo(function ActivityCard({ activity }: { activity: Activity }) {
  const t = useText();
  const formats = useFormats();
  const label = t("statistics.active", { count: formats.number(activity.total) });
  const titleOf = useCallback(
    (day: ActivityDay) =>
      t("statistics.day", { count: formats.number(day.turns), date: formats.date(day.date) }),
    [t, formats],
  );
  return (
    <Card className="min-w-0 flex-1">
      <CardHeader>
        <CardTitle>{t("statistics.activity")}</CardTitle>
        <CardDescription className="flex flex-wrap justify-between gap-x-4 text-xs">
          <span>{label}</span>
          <span>{t("statistics.streak", { count: formats.number(activity.streak) })}</span>
        </CardDescription>
      </CardHeader>
      <CardContent>
        <YearHeatmap label={label} days={activity.days} titleOf={titleOf} />
      </CardContent>
    </Card>
  );
});

/** The limits of the agents' accounts, which no range changes. Nothing if none reports them. */
function LimitsCard() {
  const t = useText();
  const agents = useAgentLimits();
  if (agents.length === 0) {
    return null;
  }
  return (
    <Card className="w-full shrink-0 @3xl:w-64">
      <CardHeader>
        <CardTitle>{t("statistics.limits")}</CardTitle>
      </CardHeader>
      <CardContent>
        <LimitDetails agents={agents} />
      </CardContent>
    </Card>
  );
}

/** What is shown instead of the charts when there is nothing to draw. */
function Note({
  icon,
  title,
  description,
  children,
}: {
  icon: ReactNode;
  title: string;
  description?: string;
  children?: ReactNode;
}) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon">{icon}</EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        {description && <EmptyDescription>{description}</EmptyDescription>}
      </EmptyHeader>
      {children && <EmptyContent>{children}</EmptyContent>}
    </Empty>
  );
}

/** How much the agents were used, when and on what. Above the range is what it does not change. */
export function StatisticsPage() {
  const t = useText();
  const { range } = route.useSearch();
  const navigate = route.useNavigate();
  const { read, failed, retry, stale } = useStatistics(range);

  let content: ReactNode;
  if (failed) {
    content = (
      <Note icon={<TriangleAlertIcon />} title={t("statistics.failed")}>
        <Button variant="outline" size="sm" onClick={retry}>
          {t("statistics.retry")}
        </Button>
      </Note>
    );
  } else if (!read) {
    content = (
      <div className="flex flex-col gap-4" aria-hidden="true">
        <Skeleton className="h-44 w-full rounded-xl" />
        <Skeleton className="h-24 w-full rounded-xl" />
        <Skeleton className="h-72 w-full rounded-xl" />
      </div>
    );
  } else if (read.activity.total === 0) {
    content = (
      <>
        <LimitsCard />
        <Note
          icon={<ChartColumnIcon />}
          title={t("statistics.empty.title")}
          description={t("statistics.empty.description")}
        />
      </>
    );
  } else {
    content = (
      <>
        <div className="flex flex-col gap-4 @3xl:flex-row @3xl:items-start">
          <ActivityCard activity={read.activity} />
          <LimitsCard />
        </div>
        <ToggleGroup
          size="sm"
          spacing={1}
          aria-label={t("statistics.range")}
          value={[range]}
          onValueChange={(value) => {
            const next = ranges.find((item) => item === value[0]);
            if (next) {
              void navigate({ search: { range: next }, replace: true });
            }
          }}
        >
          {ranges.map((item) => (
            <ToggleGroupItem key={item} value={item}>
              {t(`statistics.range.${item}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        {read.spent.total.turns === 0 ? (
          <Note icon={<ChartColumnIcon />} title={t("statistics.none")} />
        ) : (
          <div
            aria-busy={stale}
            className={`flex flex-col gap-4 transition-opacity ${stale ? "opacity-60" : ""}`}
          >
            <Totals spent={read.spent} />
            <UsageChart spent={read.spent} />
            <div className="grid items-start gap-4 @3xl:grid-cols-2">
              <Rankings spent={read.spent} />
            </div>
            <WeekHours hours={read.spent.hours} />
          </div>
        )}
      </>
    );
  }

  return (
    <div className="@container h-full [scrollbar-gutter:stable] overflow-auto">
      <div className="mx-auto flex max-w-5xl flex-col gap-4 p-4">{content}</div>
    </div>
  );
}
