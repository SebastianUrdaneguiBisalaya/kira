import { useCallback, useEffect, useMemo, useState } from "react";

import { usePagedList } from "#hooks/use-paged-list";
import { sessions } from "@kira/ipc";
import type { ProjectId, SessionCounts, SessionCursor, SessionState, WorkingTask } from "@kira/ipc";

import { useSessions } from "../sessions/store";
import { useSidebar } from "./store";

const PAGE = 50;
const ACTIVE: SessionState[] = ["waiting", "working"];
const DONE: SessionState[] = ["done"];

/** The sessions of `project`, or of all of them, in these states. */
function useSessionPages(project: ProjectId | null, states: SessionState[]) {
  const fetchPage = useCallback(
    (after: SessionCursor | null) =>
      sessions.list({ projectId: project, states, after, limit: PAGE }),
    [project, states],
  );
  return usePagedList(fetchPage);
}

/**
 * What the sidebar lists, kept up to date: the active sessions, the tasks being done for them and
 * the sessions that are done. Those are read apart, so an old session that is active comes first.
 */
export function useSidebarData() {
  const project = useSidebar((state) => state.project);
  const doneFolded = useSidebar((state) => state.doneFolded);
  const active = useSessionPages(project, ACTIVE);
  const done = useSessionPages(project, DONE);
  const [counts, setCounts] = useState<SessionCounts | null>(null);
  const [tasks, setTasks] = useState<WorkingTask[]>([]);
  const { reload: reloadActive } = active;
  const { reload: reloadDone } = done;

  useEffect(() => {
    // Only the answer to the latest read is shown.
    let latest = 0;
    const read = async () => {
      const request = ++latest;
      const [found, working] = await Promise.all([
        sessions.counts(project),
        sessions.workingTasks(),
      ]);
      if (request === latest) {
        setCounts(found);
        setTasks(working);
      }
    };
    const readAgain = () => {
      read().catch((error: unknown) => console.error(error));
    };
    readAgain();
    // A session changed anywhere: read again.
    const unsubscribe = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        readAgain();
        reloadActive();
        reloadDone();
      }
    });
    return () => {
      latest = -1;
      unsubscribe();
    };
  }, [project, reloadActive, reloadDone]);

  // The two lists arrive apart, so for a moment a session can be in both.
  const doneItems = useMemo(() => {
    const ids = new Set(active.items.map((session) => session.id));
    return done.items.filter((session) => !ids.has(session.id));
  }, [active.items, done.items]);

  return {
    counts,
    active: active.items,
    done: doneItems,
    tasks,
    loaded: active.loaded && done.loaded && counts !== null,
    // The active ones come first, so their pages do too.
    hasMore: active.hasMore || (!doneFolded && done.hasMore),
    loadMore: active.hasMore ? active.loadMore : done.loadMore,
  };
}
