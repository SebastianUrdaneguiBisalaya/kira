import { useVirtualizer } from "@tanstack/react-virtual";
import { ChevronDownIcon, ChevronRightIcon } from "lucide-react";
import { useCallback, useMemo, useRef } from "react";

import { useLoadNearEnd } from "#hooks/use-load-near-end";
import type { SessionCounts, SessionRecord, SessionState, WorkingTask } from "@kira/ipc";

import { useProviders } from "../agents/store";
import { useText } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useOpenSession, useSelectedSession } from "../sessions/navigation";
import { SessionRow } from "./session-row";
import { useSidebar } from "./store";
import { TaskRow } from "./task-row";

type Row =
  | { kind: "section"; key: string; state: SessionState; count: number }
  | { kind: "session"; key: string; session: SessionRecord }
  | { kind: "task"; key: string; task: WorkingTask };

const HEIGHTS: Record<Row["kind"], number> = { section: 28, session: 64, task: 28 };

/** Each state with its sessions, and under each of these the tasks others do for it, as one flat list. */
function toRows(
  counts: SessionCounts,
  active: SessionRecord[],
  done: SessionRecord[],
  tasks: WorkingTask[],
  doneFolded: boolean,
) {
  const rows: Row[] = [];
  const add = (state: SessionState, sessions: SessionRecord[]) => {
    rows.push({ kind: "section", key: state, state, count: counts[state] });
    for (const session of sessions) {
      rows.push({ kind: "session", key: `s${session.id}`, session });
      for (const task of tasks) {
        if (task.sessionId === session.id) {
          rows.push({ kind: "task", key: `t${task.id}`, task });
        }
      }
    }
  };
  const waiting = active.filter((session) => session.state === "waiting");
  // What needs the user comes first, and only when there is something.
  if (counts.waiting > 0 || waiting.length > 0) {
    add("waiting", waiting);
  }
  add(
    "working",
    active.filter((session) => session.state === "working"),
  );
  add("done", doneFolded ? [] : done);
  return rows;
}

/** The title of a state, which folds the sessions that are done. */
function SectionRow({ state, count }: { state: SessionState; count: number }) {
  const t = useText();
  const folded = useSidebar((store) => store.doneFolded);
  const toggleDone = useSidebar((store) => store.toggleDone);
  const content = (
    <>
      <span className="truncate">{t(`sidebar.section.${state}`)}</span>
      <span className="ml-auto tabular-nums">{count}</span>
    </>
  );
  const className =
    "flex h-full w-full items-center gap-1 px-2 text-xs font-medium text-muted-foreground";
  if (state !== "done") {
    return <p className={className}>{content}</p>;
  }
  return (
    <button
      type="button"
      aria-expanded={!folded}
      onClick={toggleDone}
      className={`${className} rounded-md text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50`}
    >
      {content}
      {folded ? (
        <ChevronRightIcon className="size-3.5 shrink-0" />
      ) : (
        <ChevronDownIcon className="size-3.5 shrink-0" />
      )}
    </button>
  );
}

/** The virtualized list of the sidebar: the sessions by state. */
export function SessionList({
  counts,
  active,
  done,
  tasks,
  hasMore,
  loadMore,
}: {
  /** Among all the sessions and not only the loaded ones. */
  counts: SessionCounts;
  active: SessionRecord[];
  done: SessionRecord[];
  tasks: WorkingTask[];
  hasMore: boolean;
  loadMore: () => void;
}) {
  const doneFolded = useSidebar((state) => state.doneFolded);
  const projects = useProjects((state) => state.all);
  const names = useProviders()?.names;
  const selected = useSelectedSession();
  const select = useOpenSession();
  const scroller = useRef<HTMLDivElement>(null);
  const rows = useMemo(
    () => toRows(counts, active, done, tasks, doneFolded),
    [counts, active, done, tasks, doneFolded],
  );
  const projectsById = useMemo(
    () => new Map(projects.map((project) => [project.id, project])),
    [projects],
  );
  // Changes with the rows, which makes the virtualizer read their heights again.
  const getItemKey = useCallback((index: number) => rows[index]?.key ?? index, [rows]);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => HEIGHTS[rows[index]?.kind ?? "session"],
    getItemKey,
    // Keeps the hover backgrounds of neighbouring rows apart.
    gap: 4,
    overscan: 8,
  });
  useLoadNearEnd(scroller, hasMore, loadMore);

  const now = Date.now();
  return (
    <div ref={scroller} className="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-auto">
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((item) => {
          const row = rows[item.index];
          if (!row) {
            return null;
          }
          return (
            <div
              key={row.key}
              style={{ height: item.size, transform: `translateY(${item.start}px)` }}
              className="absolute inset-x-0 top-0"
            >
              {row.kind === "section" ? (
                <SectionRow state={row.state} count={row.count} />
              ) : row.kind === "session" ? (
                <SessionRow
                  session={row.session}
                  project={projectsById.get(row.session.projectId)}
                  agent={names?.[row.session.provider] ?? row.session.provider}
                  selected={selected === row.session.id}
                  now={now}
                  onOpen={select}
                />
              ) : (
                <TaskRow
                  task={row.task}
                  agent={names?.[row.task.agent] ?? row.task.agent}
                  onOpen={select}
                />
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
