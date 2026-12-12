import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef } from "react";

import { useLoadNearEnd } from "#hooks/use-load-near-end";
import type { WorkflowRun } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";
import { ago } from "../sidebar/ago";

/** The virtualized list of workflow runs; the next page is read near the end. */
export function RunList({
  items,
  selected,
  hasMore,
  loadMore,
  onSelect,
}: {
  items: WorkflowRun[];
  selected: number | undefined;
  hasMore: boolean;
  loadMore: () => void;
  onSelect: (id: number) => void;
}) {
  const t = useText();
  const scroller = useRef<HTMLDivElement>(null);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 56,
    overscan: 8,
  });
  useLoadNearEnd(scroller, hasMore, loadMore);

  const now = Date.now();
  return (
    <div ref={scroller} className="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-auto">
      <ul className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((row) => {
          const run = items[row.index];
          if (!run) {
            return null;
          }
          const time = ago(Date.parse(run.updatedAt), now);
          return (
            <li
              key={run.id}
              className="absolute inset-x-0 top-0"
              style={{ height: row.size, transform: `translateY(${row.start}px)` }}
            >
              <button
                type="button"
                aria-current={selected === run.id}
                onClick={() => onSelect(run.id)}
                className={`flex size-full flex-col justify-center gap-0.5 px-3 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 ${selected === run.id ? "bg-muted" : ""}`}
              >
                <span className="flex items-center gap-2">
                  <span className="truncate text-sm">{run.title}</span>
                  <Badge variant={run.state === "failed" ? "destructive" : "secondary"}>
                    {t(`github.run.state.${run.state}`)}
                  </Badge>
                </span>
                <span className="truncate text-2xs text-muted-foreground">
                  {run.workflow} · {run.branch} · {t(time.key, { count: time.count })}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
