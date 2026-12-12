import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef } from "react";

import { useLoadNearEnd } from "#hooks/use-load-near-end";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";
import { ago } from "../sidebar/ago";
import type { Entry } from "./use-github-list";

/** The virtualized list of issues or pull requests; the next page is read near the end. */
export function ItemList({
  items,
  selected,
  hasMore,
  loadMore,
  onSelect,
}: {
  items: Entry[];
  selected: number | undefined;
  hasMore: boolean;
  loadMore: () => void;
  onSelect: (number: number) => void;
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
          const item = items[row.index];
          if (!item) {
            return null;
          }
          const time = ago(Date.parse(item.updatedAt), now);
          return (
            <li
              key={item.number}
              className="absolute inset-x-0 top-0"
              style={{ height: row.size, transform: `translateY(${row.start}px)` }}
            >
              <button
                type="button"
                aria-current={selected === item.number}
                onClick={() => onSelect(item.number)}
                className={`flex size-full flex-col justify-center gap-0.5 px-3 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 ${selected === item.number ? "bg-muted" : ""}`}
              >
                <span className="flex items-center gap-2">
                  <span className="truncate text-sm">{item.title}</span>
                  {"isDraft" in item && item.isDraft && (
                    <Badge variant="outline">{t("panel.pr.draft")}</Badge>
                  )}
                  {item.state !== "open" && (
                    <Badge variant={item.state === "merged" ? "default" : "secondary"}>
                      {t(`panel.pr.state.${item.state}`)}
                    </Badge>
                  )}
                </span>
                <span className="truncate text-2xs text-muted-foreground">
                  #{item.number} · {item.author ?? t("panel.pr.unknownAuthor")} ·{" "}
                  {t(time.key, { count: time.count })}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
