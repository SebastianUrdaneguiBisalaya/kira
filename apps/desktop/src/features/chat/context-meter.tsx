import { HoverCard, HoverCardContent, HoverCardTrigger } from "@kira/ui/components/hover-card";
import { Progress } from "@kira/ui/components/progress";

import { useText } from "../preferences/store";
import type { Totals } from "./store";

const number = new Intl.NumberFormat();

/** How full the model's window is, as a thin bar; the tokens and the cost show on hover. */
export function ContextMeter({ totals }: { totals: Totals }) {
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
            className="flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[11px] text-muted-foreground tabular-nums outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
          />
        }
      >
        <Progress value={percent ?? 0} className="w-10" aria-label={t("chat.context.title")} />
        {percent !== null && <span>{percent}%</span>}
      </HoverCardTrigger>
      <HoverCardContent side="top" className="w-60 text-xs">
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
