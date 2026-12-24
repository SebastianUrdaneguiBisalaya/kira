import { useEffect, useState } from "react";

import { ProviderIcon } from "#components/provider-icon";
import { useOnMount } from "#hooks/use-on-mount";
import type { UsageLimit } from "@kira/ipc";
import { Progress } from "@kira/ui/components/progress";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useProviders } from "../agents/store";
import { usePreferences, useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { loadLimits, useLimits } from "./store";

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

function LimitBar({ limit, agent, now }: { limit: UsageLimit; agent: string; now: number }) {
  const t = useText();
  const days = limit.windowMinutes / (24 * 60);
  const window = Number.isInteger(days)
    ? t("limits.days", { count: days })
    : t("limits.hours", { count: Math.round(limit.windowMinutes / 60) });
  // A window that already started over says nothing until the provider reports it again.
  const expired = limit.resetsAt !== null && limit.resetsAt <= now;
  const percent = expired ? null : Math.min(100, Math.round(limit.usedPercent));
  const label = `${agent} · ${t("limits.label", { window })}`;
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            aria-label={`${label}: ${percent === null ? "—" : `${percent}%`}`}
            className="flex items-center gap-1.5 rounded-sm tabular-nums outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
          />
        }
      >
        <span>{window}</span>
        <Progress value={percent ?? 0} className="w-20" aria-label={label} />
        <span>{percent === null ? "—" : `${percent}%`}</span>
      </TooltipTrigger>
      <TooltipContent side="top">
        {label}
        {" · "}
        {expired || limit.resetsAt === null
          ? t("limits.pending")
          : t("limits.resets", { date: date.format(limit.resetsAt) })}
      </TooltipContent>
    </Tooltip>
  );
}

/**
 * The limits of the open session's provider or, when none is open, of every provider that is not
 * turned off. Nothing for a provider that reports none.
 */
export function LimitBars() {
  const provider = useLive((state) => state.session?.provider);
  const providers = useLimits((state) => state.providers);
  const names = useProviders()?.names;
  const disabled = usePreferences((state) => state.saved?.disabledAgents);
  const now = useNow();
  useOnMount(loadLimits);
  return providers
    .filter(
      (item) =>
        item.limits.length > 0 &&
        (provider ? item.provider === provider : !disabled?.includes(item.provider)),
    )
    .map((item) => (
      <div key={item.provider} className="flex items-center gap-3">
        <ProviderIcon provider={item.provider} className="size-3.5 shrink-0" />
        {item.limits.map((limit) => (
          <LimitBar
            key={limit.windowMinutes}
            limit={limit}
            agent={names?.[item.provider] ?? item.provider}
            now={now}
          />
        ))}
      </div>
    ));
}
