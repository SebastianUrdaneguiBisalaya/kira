import { HoverCard, HoverCardContent, HoverCardTrigger } from "@kira/ui/components/hover-card";
import { Progress } from "@kira/ui/components/progress";

import { useText } from "../preferences/store";
import type { Totals } from "./store";

const number = new Intl.NumberFormat();
const compact = new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 1 });

/** What the session spent and how full the model's window is; the exact counts show on hover. */
export function SessionUsage({ totals }: { totals: Totals }) {
  const t = useText();
  const percent =
    totals.window && totals.window > 0
      ? Math.min(100, Math.round((totals.context / totals.window) * 100))
      : null;
  return (
    <HoverCard>
      <HoverCardTrigger
        render={
          <button
            type="button"
            aria-label={t("chat.context.title")}
            className="flex items-center gap-3 rounded-lg border bg-card px-2.5 py-1 text-2xs text-muted-foreground tabular-nums outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
          />
        }
      >
        <span className="flex items-center gap-1.5">
          <Progress value={percent ?? 0} className="w-16" aria-label={t("chat.context.title")} />
          {percent !== null && <span>{percent}%</span>}
        </span>
        <span>
          {t("chat.usage", {
            input: compact.format(totals.input + totals.cached),
            output: compact.format(totals.output),
          })}
        </span>
        {/* The provider reports a cost or it does not; without one it is left out. */}
        {totals.cost !== null && <span>${totals.cost.toFixed(2)}</span>}
      </HoverCardTrigger>
      <HoverCardContent side="top" align="end" className="w-60 text-xs">
        <p className="mb-2 font-medium">{t("chat.context.title")}</p>
        {totals.window ? (
          <p className="mb-2 text-muted-foreground">
            {t("chat.context.used", {
              used: number.format(totals.context),
              total: number.format(totals.window),
            })}
          </p>
        ) : (
          <p className="mb-2 text-muted-foreground">{t("chat.context.unknown")}</p>
        )}
        <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-muted-foreground tabular-nums">
          <dt>{t("chat.context.input")}</dt>
          <dd className="text-right">{number.format(totals.input + totals.cached)}</dd>
          <dt>{t("chat.context.output")}</dt>
          <dd className="text-right">{number.format(totals.output)}</dd>
          {totals.cost !== null && (
            <>
              <dt>{t("chat.context.cost")}</dt>
              <dd className="text-right">${totals.cost.toFixed(2)}</dd>
            </>
          )}
        </dl>
      </HoverCardContent>
    </HoverCard>
  );
}
