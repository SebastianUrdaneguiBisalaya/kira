import { AppSpotlight } from "#components/app-window/app-spotlight";
import { cn } from "@kira/ui/lib/utils";

import type { Pane } from "./panes";

/** One full screen: the feature in words and the part of the app that does it. */
export function FeaturePane({ pane }: { pane: Pane }) {
  const above = pane.layout === "above";
  return (
    <article
      data-pane=""
      className={cn(
        "relative flex min-h-svh flex-col gap-5 px-[max(5vw,1.25rem)] pt-8 pb-[96px] min-[900px]:gap-8 min-[900px]:pt-14 min-[900px]:pb-[104px]",
        "motion-safe:absolute motion-safe:inset-0 motion-safe:min-h-0",
        !above && "min-[900px]:grid min-[900px]:grid-cols-[5fr_7fr] min-[900px]:gap-[6vw]",
        pane.layout === "beside-reversed" && "min-[900px]:grid-cols-[7fr_5fr]",
        pane.background,
      )}
    >
      <div
        data-pane-content=""
        className={cn(
          above
            ? "min-[900px]:grid min-[900px]:grid-cols-[7fr_5fr] min-[900px]:items-end min-[900px]:gap-[6vw]"
            : "self-center",
          pane.layout === "beside-reversed" && "min-[900px]:order-2",
        )}
      >
        <h2 className="font-heading text-[clamp(2.125rem,4.4vw,4rem)] leading-[1.05] font-medium tracking-[-0.035em] text-balance min-[900px]:text-[clamp(2.5rem,min(5.4vw,10.6vh),5.5rem)]">
          {pane.title}
        </h2>
        <p
          className={cn(
            "max-w-[29em] text-base text-pretty text-[#e2deda] min-[900px]:text-[1.1875rem]",
            above ? "mt-4 min-[900px]:mt-0" : "mt-4 min-[900px]:mt-5",
          )}
        >
          {pane.text}
        </p>
      </div>
      <div data-pane-content="" className="min-h-[18rem] flex-1 motion-safe:min-h-0">
        <AppSpotlight parts={pane.parts} label={pane.label} />
      </div>
    </article>
  );
}
