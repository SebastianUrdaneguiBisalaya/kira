import { useVirtualizer } from "@tanstack/react-virtual";
import { useCallback, useMemo, useRef } from "react";

import { useLoadNearEnd } from "#hooks/use-load-near-end";
import { usePagedList } from "#hooks/use-paged-list";
import { github, links } from "@kira/ipc";
import type { CommitSummary, GitHubTarget } from "@kira/ipc";

import { useText } from "../preferences/store";
import { ago } from "./ago";

const PAGE = 30;

/** The latest commits of the project at `dir`, read page by page as the user scrolls. */
export function RecentCommits({ dir }: { dir: string }) {
  const t = useText();
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const fetchPage = useCallback(
    (after: string | null) => github.commits(target, after, PAGE),
    [target],
  );
  const { items, loaded, hasMore, loadMore } = usePagedList(fetchPage);
  const scroller = useRef<HTMLDivElement>(null);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 44,
    overscan: 6,
  });
  useLoadNearEnd(scroller, hasMore, loadMore);

  const open = useCallback(
    (commit: CommitSummary) =>
      links.open(commit.url).catch((error: unknown) => console.error(error)),
    [],
  );

  const now = Date.now();
  return (
    <div className="flex flex-col gap-1">
      <h3 className="text-xs font-medium">{t("profile.commits")}</h3>
      <div
        ref={scroller}
        className="h-52 [scrollbar-gutter:stable] overflow-auto rounded-md border"
      >
        {loaded && items.length === 0 ? (
          <p className="p-3 text-xs text-muted-foreground">{t("profile.commits.empty")}</p>
        ) : (
          <ul className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((row) => {
              const commit = items[row.index];
              if (!commit) {
                return null;
              }
              const time = ago(Date.parse(commit.date), now);
              return (
                <li
                  key={commit.id}
                  className="absolute inset-x-0 top-0"
                  style={{ height: row.size, transform: `translateY(${row.start}px)` }}
                >
                  <button
                    type="button"
                    onClick={() => void open(commit)}
                    className="flex size-full flex-col justify-center gap-0.5 px-2 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
                  >
                    <span className="truncate text-xs">{commit.title}</span>
                    <span className="truncate text-2xs text-muted-foreground">
                      {commit.id.slice(0, 7)} · {commit.author ?? t("panel.pr.unknownAuthor")} ·{" "}
                      {t(time.key, { count: time.count })}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
