import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ChevronDownIcon,
  ChevronRightIcon,
  GitBranchIcon,
  PencilIcon,
  PlusIcon,
  Trash2Icon,
} from "lucide-react";
import { useRef } from "react";

import { IconButton } from "#components/icon-button";
import { useLoadNearEnd } from "#hooks/use-load-near-end";
import type { Project, SessionRecord } from "@kira/ipc";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@kira/ui/components/context-menu";

import { useText } from "../preferences/store";
import { ProjectMenu } from "../projects/project-menu";
import { useProjects } from "../projects/store";
import { useSessionActions } from "../sessions/actions";
import { useOpenSession, useSelectedSession, useStartNew } from "../sessions/navigation";
import { ago } from "./ago";
import { StateDot } from "./state-dot";
import { useSidebar } from "./store";

type Row =
  | { kind: "project"; project: Project; count: number; folded: boolean }
  | { kind: "session"; session: SessionRecord; place: string | null };

const lastSegment = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .at(-1) ?? path;

/** Projects with their sessions, folded or not, as one flat list of rows. */
function toRows(
  projects: Project[],
  items: SessionRecord[],
  counts: Record<string, number>,
  folded: Record<string, true>,
  filtered: boolean,
) {
  const rows: Row[] = [];
  for (const project of projects) {
    const own = items.filter((session) => session.projectId === project.id);
    const count = counts[project.id] ?? 0;
    // With a state chosen, only the projects that have sessions in it.
    if (count === 0 && filtered) {
      continue;
    }
    const isFolded = folded[project.id] === true;
    rows.push({ kind: "project", project, count, folded: isFolded });
    if (!isFolded) {
      for (const session of own) {
        // The branch it started on; older sessions have none, so a worktree shows its folder.
        const place =
          session.branch ??
          (session.workingDir === project.path ? null : lastSegment(session.workingDir));
        rows.push({ kind: "session", session, place });
      }
    }
  }
  return rows;
}

/** The virtualized list of the sidebar. */
export function SessionList({
  projects,
  items,
  counts,
  hasMore,
  loadMore,
}: {
  projects: Project[];
  items: SessionRecord[];
  /** Sessions per project, among all of them and not only the loaded ones. */
  counts: Record<string, number>;
  hasMore: boolean;
  loadMore: () => void;
}) {
  const t = useText();
  const folded = useSidebar((state) => state.folded);
  const toggleFolded = useSidebar((state) => state.toggleFolded);
  const selected = useSelectedSession();
  const select = useOpenSession();
  const startNew = useStartNew();
  // A project whose folder is gone cannot start sessions.
  const available = useProjects((state) => state.available);
  const rename = useSessionActions((state) => state.rename);
  const remove = useSessionActions((state) => state.remove);
  const scroller = useRef<HTMLDivElement>(null);
  const filtered = useSidebar((state) => state.states.length > 0);
  const rows = toRows(projects, items, counts, folded, filtered);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => (rows[index]?.kind === "project" ? 28 : 44),
    // Keeps the hover backgrounds of neighbouring rows apart.
    gap: 4,
    overscan: 8,
  });
  const virtualItems = virtualizer.getVirtualItems();
  useLoadNearEnd(scroller, hasMore, loadMore);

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
              <div
                key={`p${row.project.id}`}
                style={style}
                className="absolute inset-x-0 top-0 flex items-center gap-1"
              >
                <ProjectMenu
                  project={row.project}
                  trigger={
                    // The label is the trigger's children, which the rule cannot see through `render`.
                    // oxlint-disable-next-line jsx-a11y/control-has-associated-label
                    <button
                      type="button"
                      aria-expanded={!row.folded}
                      onClick={() => toggleFolded(row.project.id)}
                      className="flex h-full min-w-0 flex-1 items-center gap-1 rounded-md px-2 text-left text-xs font-medium text-muted-foreground outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
                    />
                  }
                >
                  {row.folded ? (
                    <ChevronRightIcon className="size-3.5" />
                  ) : (
                    <ChevronDownIcon className="size-3.5" />
                  )}
                  <span className="truncate">{row.project.name}</span>
                  <span className="ml-auto">{row.count}</span>
                </ProjectMenu>
                {available.some((open) => open.id === row.project.id) && (
                  <IconButton
                    label={t("sidebar.newSessionIn", { name: row.project.name })}
                    onClick={() => startNew(row.project.id)}
                  >
                    <PlusIcon />
                  </IconButton>
                )}
              </div>
            );
          }
          const { session, place } = row;
          const time = ago(session.updatedAt, now);
          return (
            <ContextMenu key={`s${session.id}`}>
              <ContextMenuTrigger
                render={
                  // The label is the trigger's children, which the rule cannot see through `render`.
                  // oxlint-disable-next-line jsx-a11y/control-has-associated-label
                  <button
                    type="button"
                    style={style}
                    aria-current={selected === session.id}
                    onClick={() => select(session.id)}
                    className={`absolute inset-x-0 top-0 flex flex-col justify-center gap-0.5 rounded-md px-2 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 ${selected === session.id ? "bg-muted" : ""}`}
                  />
                }
              >
                <span className="flex items-center gap-2">
                  <StateDot state={session.state} />
                  <span className="truncate text-sm">{session.title}</span>
                  <span className="ml-auto shrink-0 text-2xs text-muted-foreground">
                    {t(time.key, { count: time.count })}
                  </span>
                </span>
                {place && (
                  <span className="flex items-center gap-1 truncate pl-4 text-2xs text-muted-foreground">
                    <GitBranchIcon className="size-3 shrink-0" />
                    <span className="truncate">{place}</span>
                  </span>
                )}
              </ContextMenuTrigger>
              <ContextMenuContent>
                <ContextMenuItem onClick={() => rename(session)}>
                  <PencilIcon />
                  {t("session.menu.rename")}
                </ContextMenuItem>
                <ContextMenuItem variant="destructive" onClick={() => remove(session)}>
                  <Trash2Icon />
                  {t("session.menu.delete")}
                </ContextMenuItem>
              </ContextMenuContent>
            </ContextMenu>
          );
        })}
      </div>
    </div>
  );
}
