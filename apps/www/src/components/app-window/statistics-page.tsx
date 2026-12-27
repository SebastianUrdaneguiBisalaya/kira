import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@kira/ui/components/card";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { agents } from "./agents";
import { statistics, use } from "./sample-data";
import type { Agent } from "./sample-data";

const ranges = ["24 h", "7 days", "30 days", "90 days"];

const shades = ["bg-muted", "bg-heat/25", "bg-heat/50", "bg-heat/75", "bg-heat"];

/** The shade of each day of 52 weeks, always the same: busier lately and quiet on weekends. */
const days = Array.from({ length: 52 * 7 }, (_, day) => {
  const weekday = day % 7;
  const wave = Math.sin((day + 1) * 12.9898) * 43758.5453;
  const noise = wave - Math.floor(wave);
  const most = 2 + (day / 364) * 3;
  const level = Math.floor(noise * most * (weekday === 0 || weekday === 6 ? 0.5 : 1));
  return { day, shade: shades[level] ?? "bg-heat" };
});

const series: { id: Agent; color: string }[] = [
  { id: "claude", color: "var(--chart-1)" },
  { id: "codex", color: "var(--chart-2)" },
  { id: "antigravity", color: "var(--chart-3)" },
  { id: "opencode", color: "var(--chart-4)" },
];

/** The top of the chart, in the unit of `use`. */
const top = 120;

/** Tokens as the app writes them, from the unit of `use`. */
const tokens = (value: number) => `${Number((value / 10).toFixed(1))}M`;

const totalOf = (id: Agent) => use.reduce((sum, day) => sum + day[id], 0);

const [turns, ...others] = statistics.figures;
const figures = [
  ...(turns ? [turns] : []),
  { label: "Tokens", value: tokens(series.reduce((sum, { id }) => sum + totalOf(id), 0)) },
  ...others,
];

/** Tokens by day, stacked by agent. Drawn with boxes, so the page does not load a chart library. */
function UsageChart() {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Use over time</CardTitle>
        <CardDescription className="truncate text-xs">
          Input, cached input and output.
        </CardDescription>
        <CardAction>
          <ToggleGroup size="sm" spacing={1} value={["Tokens"]}>
            <ToggleGroupItem value="Tokens">Tokens</ToggleGroupItem>
            <ToggleGroupItem value="Cost">Cost</ToggleGroupItem>
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3 text-xs">
        <div className="grid grid-cols-[auto_1fr] gap-x-2 gap-y-2 text-muted-foreground">
          <div className="flex h-28 flex-col justify-between text-right leading-none tabular-nums">
            {[top, (top * 2) / 3, top / 3, 0].map((value) => (
              <span key={value} className="-my-1.5">
                {tokens(value)}
              </span>
            ))}
          </div>
          <div className="relative h-28">
            <div className="absolute inset-0 flex flex-col justify-between">
              {[0, 1, 2, 3].map((line) => (
                <span key={line} className="h-px bg-border/50" />
              ))}
            </div>
            <div className="absolute inset-0 flex items-end gap-1">
              {use.map((day) => (
                <span
                  key={day.day}
                  className="flex h-full flex-1 flex-col-reverse gap-0.5 *:last:rounded-t-[3px]"
                >
                  {series
                    .filter(({ id }) => day[id] > 0)
                    .map(({ id, color }) => (
                      <span
                        key={id}
                        style={{ height: `${(day[id] / top) * 100}%`, backgroundColor: color }}
                      />
                    ))}
                </span>
              ))}
            </div>
          </div>
          <div className="col-start-2 flex justify-between">
            {statistics.days.map((day) => (
              <span key={day}>{day}</span>
            ))}
          </div>
        </div>
        <ul className="flex flex-wrap gap-x-5 gap-y-1">
          {series.map(({ id, color }) => (
            <li key={id} className="flex items-center gap-1.5">
              <span className="size-2 rounded-[2px]" style={{ backgroundColor: color }} />
              <span className="text-muted-foreground">{agents[id].name}</span>
              <span className="font-medium">{tokens(totalOf(id))}</span>
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  );
}

/** The statistics page: a year of activity, and the totals and the use over time of a month. */
export function StatisticsPage() {
  return (
    <div data-part="statistics" className="min-w-0 flex-1 overflow-hidden">
      <div className="mx-auto flex max-w-5xl flex-col gap-3 p-3">
        <Card>
          <CardHeader>
            <CardTitle>Activity</CardTitle>
            <CardDescription className="flex flex-wrap justify-between gap-x-4 text-xs">
              <span>{statistics.year}</span>
              <span>{statistics.streak}</span>
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="grid auto-cols-fr grid-flow-col grid-rows-7 gap-px">
              {days.map(({ day, shade }) => (
                <span key={day} className={`aspect-square rounded-[2px] ${shade}`} />
              ))}
            </div>
          </CardContent>
        </Card>
        <ToggleGroup size="sm" spacing={1} value={["30 days"]}>
          {ranges.map((range) => (
            <ToggleGroupItem key={range} value={range}>
              {range}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <Card>
          <CardContent>
            <dl className="grid grid-cols-[repeat(auto-fit,minmax(7rem,1fr))] gap-4">
              {figures.map((figure) => (
                <div key={figure.label} className="flex flex-col gap-1">
                  <dt className="text-xs text-muted-foreground">{figure.label}</dt>
                  <dd className="text-xl font-semibold whitespace-nowrap">{figure.value}</dd>
                </div>
              ))}
            </dl>
          </CardContent>
        </Card>
        <UsageChart />
      </div>
    </div>
  );
}
