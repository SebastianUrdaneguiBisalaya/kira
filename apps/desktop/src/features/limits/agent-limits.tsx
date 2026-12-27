import { useEffect, useMemo, useState } from "react";

import { ProviderIcon } from "#components/provider-icon";
import { useOnMount } from "#hooks/use-on-mount";
import type { ProviderLimits, UsageLimit } from "@kira/ipc";
import { HoverCard, HoverCardContent, HoverCardTrigger } from "@kira/ui/components/hover-card";
import { Progress } from "@kira/ui/components/progress";

import { useProviders } from "../agents/store";
import { usePreferences, useText } from "../preferences/store";
import { loadLimits, useLimits } from "./store";
import { useLimitsRefresh } from "./use-limits-refresh";

const WEEK = 7 * 24 * 60;

/** From these percentages on, a limit is close and almost reached. */
const CLOSE = 80;
const ALMOST = 90;

const date = new Intl.DateTimeFormat(undefined, {
  weekday: "short",
  hour: "numeric",
  minute: "2-digit",
});

/** The time, read again every minute, so a window that starts over is noticed while idle. */
function useNow() {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** `null` once the window started over or what was saved is old: nothing is known until the provider reports it again. */
function percentOf(limit: UsageLimit, now: number) {
  return limit.resetsAt !== null && limit.resetsAt <= now
    ? null
    : Math.min(100, Math.round(limit.usedPercent));
}

const shown = (percent: number | null) => (percent === null ? "—" : `${percent}%`);

/** The colors of a percentage, for its text and for its bar. */
function toneOf(percent: number | null) {
  if (percent !== null && percent >= ALMOST) {
    return { text: "text-destructive", bar: "[&_[data-slot=progress-indicator]]:bg-destructive" };
  }
  if (percent !== null && percent >= CLOSE) {
    return { text: "text-caution", bar: "[&_[data-slot=progress-indicator]]:bg-caution" };
  }
  return { text: "", bar: "" };
}

/** One limit in the details: how much of it is used and when it starts over. */
function LimitRow({ limit, now }: { limit: UsageLimit; now: number }) {
  const t = useText();
  const days = limit.windowMinutes / (24 * 60);
  const label = t("limits.label", {
    window: Number.isInteger(days)
      ? t("limits.days", { count: days })
      : t("limits.hours", { count: Math.round(limit.windowMinutes / 60) }),
  });
  const percent = percentOf(limit, now);
  const tone = toneOf(percent);
  return (
    <li className="flex flex-col gap-1.5">
      <p className="flex justify-between gap-4">
        <span>{label}</span>
        <span className={`tabular-nums ${tone.text}`}>{shown(percent)}</span>
      </p>
      <Progress value={percent ?? 0} className={tone.bar} aria-label={label} />
      <p className="text-muted-foreground">
        {percent === null || limit.resetsAt === null
          ? t("limits.pending")
          : t("limits.resets", { date: date.format(limit.resetsAt) })}
      </p>
    </li>
  );
}

/**
 * An agent's icon and the percentage of its weekly limit, or of the longest it reports. The color
 * follows its fullest limit, since the shorter one can stop the agent first.
 */
function AgentLimit({
  provider,
  limits,
  name,
  now,
}: ProviderLimits & { name: string; now: number }) {
  const t = useText();
  const main =
    limits.find((limit) => limit.windowMinutes === WEEK) ??
    limits.reduce((longest, limit) =>
      limit.windowMinutes > longest.windowMinutes ? limit : longest,
    );
  const percent = percentOf(main, now);
  const tone = toneOf(Math.max(...limits.map((limit) => percentOf(limit, now) ?? 0)));
  const title = t("limits.title", { agent: name });
  return (
    <HoverCard>
      <HoverCardTrigger
        render={
          <button
            type="button"
            aria-label={`${title}: ${shown(percent)}`}
            className={`flex items-center gap-1.5 rounded-sm tabular-nums outline-none focus-visible:ring-3 focus-visible:ring-ring/50 ${tone.text}`}
          />
        }
      >
        <ProviderIcon provider={provider} className="size-3.5 shrink-0" />
        {shown(percent)}
      </HoverCardTrigger>
      <HoverCardContent side="top" align="end" className="text-xs">
        <p className="mb-3 flex items-center gap-1.5 font-medium">
          <ProviderIcon provider={provider} className="size-3.5 shrink-0" />
          {title}
        </p>
        <LimitList limits={limits} now={now} />
      </HoverCardContent>
    </HoverCard>
  );
}

/** The limits of one agent, side by side where they fit. */
function LimitList({ limits, now }: { limits: UsageLimit[]; now: number }) {
  return (
    <ul className="grid grid-cols-[repeat(auto-fit,minmax(12rem,1fr))] gap-x-6 gap-y-3">
      {limits.map((limit) => (
        <LimitRow key={limit.windowMinutes} limit={limit} now={now} />
      ))}
    </ul>
  );
}

/** The agents that report limits and are not turned off, with their names. */
export function useAgentLimits() {
  const providers = useLimits((state) => state.providers);
  const names = useProviders()?.names;
  const disabled = usePreferences((state) => state.saved?.disabledAgents);
  useOnMount(loadLimits);
  return useMemo(
    () =>
      providers
        .filter((item) => item.limits.length > 0 && !disabled?.includes(item.provider))
        .map(({ provider, limits }) => ({
          provider,
          limits,
          name: names?.[provider] ?? provider,
        })),
    [providers, names, disabled],
  );
}

/** Every limit of the given agents in full, for a page with room for them. */
export function LimitDetails({ agents }: { agents: ReturnType<typeof useAgentLimits> }) {
  const now = useNow();
  return (
    <div className="grid grid-cols-[repeat(auto-fit,minmax(16rem,1fr))] gap-x-10 gap-y-4 text-xs">
      {agents.map((agent) => (
        <section key={agent.provider} aria-label={agent.name} className="flex flex-col gap-2">
          <p className="flex items-center gap-1.5 font-medium">
            <ProviderIcon provider={agent.provider} className="size-3.5 shrink-0" />
            {agent.name}
          </p>
          <LimitList limits={agent.limits} now={now} />
        </section>
      ))}
    </div>
  );
}

/**
 * The limits of every agent that is not turned off. They belong to the account, so they are the
 * same whatever session is open. Nothing for an agent that reports none.
 */
export function AgentLimits() {
  useLimitsRefresh();
  const agents = useAgentLimits();
  const now = useNow();
  return agents.map((agent) => (
    <AgentLimit
      key={agent.provider}
      provider={agent.provider}
      limits={agent.limits}
      name={agent.name}
      now={now}
    />
  ));
}
