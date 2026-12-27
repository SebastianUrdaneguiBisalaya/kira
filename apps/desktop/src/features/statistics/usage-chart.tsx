import { memo, useMemo, useState } from "react";
import type { ComponentProps } from "react";
import { Bar, BarChart, BarStack, CartesianGrid, Rectangle, XAxis, YAxis } from "recharts";
import type { BarShapeProps } from "recharts";

import type { Period, ProviderId, Statistics } from "@kira/ipc";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@kira/ui/components/card";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "@kira/ui/components/chart";
import type { ChartConfig } from "@kira/ui/components/chart";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { useAgents, useProviders } from "../agents/store";
import { useText } from "../preferences/store";
import { tokensOf, useFormats } from "./format";
import type { Formats } from "./format";

type TooltipProps = ComponentProps<typeof ChartTooltipContent>;

const measures = ["tokens", "cost"] as const;

type Measure = (typeof measures)[number];

/** Colors of the theme for series; an agent after the last one is gray. */
const COLORS = 5;

/** Space between two agents of one bar, in pixels. */
const GAP = 2;

const color = (index: number) =>
  index < COLORS ? `var(--chart-${index + 1})` : "var(--muted-foreground)";

/** One agent's part of a bar, apart from the one below it. */
function Segment(props: BarShapeProps) {
  const { value, height } = props;
  const raised = Array.isArray(value) && Number(value[0]) > 0;
  return <Rectangle {...props} height={raised ? Math.max(height - GAP, 1) : height} />;
}

/** What each agent spent in a period, by its id. */
function rowOf(period: Period, measure: Measure) {
  const spent: Record<ProviderId, number> = {};
  for (const { provider, spent: item } of period.models) {
    const value = measure === "tokens" ? tokensOf(item.usage) : (item.usage.costUsd ?? 0);
    spent[provider] = (spent[provider] ?? 0) + value;
  }
  return { start: period.start, spent };
}

/** The agents used, in the order Kira knows them, so each keeps its color in every range. */
function useSeries(periods: Period[]) {
  const names = useProviders()?.names;
  const known = useAgents((state) => state.agents);
  return useMemo(() => {
    const order = known?.map((agent) => agent.id) ?? [];
    const used = new Set(periods.flatMap((period) => period.models.map((item) => item.provider)));
    const unknown = [...used].filter((id) => !order.includes(id));
    unknown.sort();
    return [...order, ...unknown]
      .map((id, index) => ({ id, name: names?.[id] ?? id, color: color(index) }))
      .filter(({ id }) => used.has(id));
  }, [periods, names, known]);
}

/** What the tooltip of a bar says: its period and each agent's value. */
function tooltipOf(formats: Formats, show: (value: number) => string) {
  const periodOf: TooltipProps["labelFormatter"] = (_, payload) => {
    const start: unknown = payload[0]?.payload?.start;
    return typeof start === "string" ? formats.period(start) : null;
  };
  const tooltipRow: TooltipProps["formatter"] = (value, name, item) => (
    <>
      <span
        aria-hidden="true"
        className="w-1 rounded-full"
        style={{ backgroundColor: item.color }}
      />
      <span className="flex-1 text-muted-foreground">{name}</span>
      <span className="font-medium tabular-nums">{show(Number(value))}</span>
    </>
  );
  return { periodOf, tooltipRow };
}

/** Tokens or reported cost over time, stacked by agent. The key under it gives each agent's total. */
export const UsageChart = memo(function UsageChart({ spent }: { spent: Statistics }) {
  const t = useText();
  const formats = useFormats();
  const [measure, setMeasure] = useState<Measure>("tokens");
  const agents = useSeries(spent.periods);
  const rows = useMemo(
    () => spent.periods.map((period) => rowOf(period, measure)),
    [spent.periods, measure],
  );
  const series = useMemo(
    () =>
      agents.map((agent) =>
        Object.assign({}, agent, {
          total: rows.reduce((sum, row) => sum + (row.spent[agent.id] ?? 0), 0),
        }),
      ),
    [agents, rows],
  );
  const config = useMemo<ChartConfig>(
    () => Object.fromEntries(agents.map((agent) => [agent.id, { label: agent.name }])),
    [agents],
  );
  const show = measure === "tokens" ? formats.compact : formats.cost;
  const missing = spent.total.turnsWithoutCost;
  const note =
    measure === "tokens"
      ? t("statistics.tokens.note")
      : missing > 0
        ? t("statistics.cost.missing", { count: formats.number(missing) })
        : t("statistics.cost.note");
  const { periodOf, tooltipRow } = useMemo(() => tooltipOf(formats, show), [formats, show]);

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("statistics.chart")}</CardTitle>
        {/* Always one line, so changing the measure does not change the height. */}
        <CardDescription className="truncate text-xs" title={note}>
          {note}
        </CardDescription>
        <CardAction>
          <ToggleGroup
            size="sm"
            spacing={1}
            aria-label={t("statistics.measure")}
            value={[measure]}
            onValueChange={(value) => {
              const next = measures.find((item) => item === value[0]);
              if (next) {
                setMeasure(next);
              }
            }}
          >
            {measures.map((item) => (
              <ToggleGroupItem key={item} value={item}>
                {t(`statistics.${item}`)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <ChartContainer config={config} className="aspect-auto h-56 w-full">
          <BarChart
            data={rows}
            aria-label={`${t("statistics.chart")}: ${t(`statistics.${measure}`)}`}
            margin={{ top: 4, right: 0, bottom: 0, left: 0 }}
          >
            <CartesianGrid vertical={false} />
            <XAxis
              dataKey="start"
              tickFormatter={formats.period}
              tickLine={false}
              axisLine={false}
              tickMargin={8}
              minTickGap={24}
            />
            <YAxis tickFormatter={show} tickLine={false} axisLine={false} width="auto" />
            <ChartTooltip
              isAnimationActive={false}
              content={<ChartTooltipContent labelFormatter={periodOf} formatter={tooltipRow} />}
            />
            <BarStack radius={[4, 4, 0, 0]}>
              {series.map((agent) => (
                <Bar
                  key={agent.id}
                  dataKey={`spent.${agent.id}`}
                  name={agent.name}
                  fill={agent.color}
                  maxBarSize={24}
                  shape={Segment}
                  isAnimationActive={false}
                />
              ))}
            </BarStack>
          </BarChart>
        </ChartContainer>
        <ul className="flex flex-wrap gap-x-5 gap-y-1 text-xs">
          {series.map((agent) => (
            <li key={agent.id} className="flex items-center gap-1.5">
              <span
                aria-hidden="true"
                className="size-2 rounded-[2px]"
                style={{ backgroundColor: agent.color }}
              />
              <span className="text-muted-foreground">{agent.name}</span>
              <span className="font-medium">{show(agent.total)}</span>
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  );
});
