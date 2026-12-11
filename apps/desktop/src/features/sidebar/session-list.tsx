import { useVirtualizer } from "@tanstack/react-virtual";
import { ChevronDownIcon, ChevronRightIcon } from "lucide-react";
import { useEffect, useRef } from "react";

import type { Project, SessionRecord } from "@kira/ipc";

import { useText } from "../preferences/store";
import { useSessions } from "../sessions/store";
import { ago } from "./ago";
import { StateDot } from "./state-dot";
import { useSidebar } from "./store";

type Row =
  | { kind: "project"; project: Project; count: number; folded: boolean }
  | { kind: "session"; session: SessionRecord; worktree: string | null };

const lastSegment = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .at(-1) ?? path;

/** Projects with their sessions, folded or not, as one flat list of rows. */
function toRows(projects: Project[], items: SessionRecord[], folded: Record<string, true>) {
  const rows: Row[] = [];
  for (const project of projects) {
    const own = items.filter((session) => session.projectId === project.id);
    if (own.length === 0 && items.length > 0) {
      continue;
    }
    const isFolded = folded[project.id] === true;
    rows.push({ kind: "project", project, count: own.length, folded: isFolded });
    if (!isFolded) {
      for (const session of own) {
        // A session in its own worktree shows that folder; one in the project shows nothing.
        const worktree =
          session.workingDir === project.path ? null : lastSegment(session.workingDir);
        rows.push({ kind: "session", session, worktree });
      }
    }
  }
  return rows;
}

/** The virtualized list of the sidebar. */
export function SessionList({
  projects,
  items,
  hasMore,
  loadMore,
}: {
  projects: Project[];
  items: SessionRecord[];
  hasMore: boolean;
  loadMore: () => Promise<void>;
}) {
  const t = useText();
  const folded = useSidebar((state) => state.folded);
  const toggleFolded = useSidebar((state) => state.toggleFolded);
  const selected = useSessions((state) => state.selected);
  const select = useSessions((state) => state.select);
  const scroller = useRef<HTMLDivElement>(null);
  const rows = toRows(projects, items, folded);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => (rows[index]?.kind === "project" ? 32 : 48),
    overscan: 8,
  });
  const virtualItems = virtualizer.getVirtualItems();
  const last = virtualItems.at(-1)?.index ?? 0;

  // Reading the next page when the end of the list is near.
  useEffect(() => {
    if (hasMore && last >= rows.length - 5) {
      void loadMore();
    }
  }, [hasMore, last, rows.length, loadMore]);

  const now = Date.now();
  return (
    <div ref={scroller} className="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-auto">
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualItems.map((item) => {
          const row = rows[item.index];
          if (!row) {
            return null;
          }
          const style = { height: item.size, transform: `translateY(${item.start}px)` };
          if (row.kind === "project") {
            return (
              <button
                key={`p${row.project.id}`}
                type="button"
                style={style}
                aria-expanded={!row.folded}
                onClick={() => toggleFolded(row.project.id)}
                className="absolute inset-x-0 top-0 flex items-center gap-1 rounded-md px-2 text-left text-xs font-medium text-muted-foreground outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
              >
                {row.folded ? (
                  <ChevronRightIcon className="size-3.5" />
                ) : (
                  <ChevronDownIcon className="size-3.5" />
                )}
                <span className="truncate">{row.project.name}</span>
                <span className="ml-auto">{row.count}</span>
              </button>
            );
          }
          const { session, worktree } = row;
          const time = ago(session.updatedAt, now);
          return (
            <button
              key={`s${session.id}`}
              type="button"
              style={style}
              aria-current={selected === session.id}
              onClick={() => select(session.id)}
              className={`absolute inset-x-0 top-0 flex flex-col justify-center gap-0.5 rounded-md px-2 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 ${selected === session.id ? "bg-muted" : ""}`}
            >
              <span className="flex items-center gap-2">
                <StateDot state={session.state} />
                <span className="truncate text-sm">{session.title}</span>
                <span className="ml-auto shrink-0 text-xs text-muted-foreground">
                  {t(time.key, { count: time.count })}
                </span>
              </span>
              {worktree && (
                <span className="truncate pl-4 text-xs text-muted-foreground">{worktree}</span>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
}
