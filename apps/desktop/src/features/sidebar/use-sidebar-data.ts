import { useCallback, useEffect, useRef, useState } from "react";

import { projects as projectsApi, sessions } from "@kira/ipc";
import type { Project, SessionCursor, SessionRecord } from "@kira/ipc";

import { useSessions } from "../sessions/store";
import { useSidebar } from "./store";

const PAGE = 50;

/** The projects and the sessions the sidebar lists, read by pages and kept up to date. */
export function useSidebarData() {
  const project = useSidebar((state) => state.project);
  const states = useSidebar((state) => state.states);
  const [projects, setProjects] = useState<Project[]>([]);
  const [items, setItems] = useState<SessionRecord[]>([]);
  const [next, setNext] = useState<SessionCursor | null>(null);
  const [loaded, setLoaded] = useState(false);
  const busy = useRef(false);
  const latest = useRef(0);

  const reload = useCallback(
    (what: { projects: boolean; sessions: boolean }) => {
      const request = ++latest.current;
      if (what.projects) {
        projectsApi.list().then(setProjects, (error: unknown) => console.error(error));
      }
      if (what.sessions) {
        sessions.list({ projectId: project, states, limit: PAGE }).then(
          (page) => {
            // Only the latest first page counts, so an old answer never replaces a newer one.
            if (request === latest.current) {
              setItems(page.items);
              setNext(page.next);
              setLoaded(true);
            }
            return undefined;
          },
          (error: unknown) => console.error(error),
        );
      }
    },
    [project, states],
  );

  useEffect(() => {
    reload({ projects: true, sessions: true });
    // A session changed anywhere: read again.
    return useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        reload({ projects: true, sessions: true });
      }
    });
  }, [reload]);

  const loadMore = useCallback(async () => {
    if (!next || busy.current) {
      return;
    }
    busy.current = true;
    const request = latest.current;
    try {
      const page = await sessions.list({ projectId: project, states, after: next, limit: PAGE });
      if (request === latest.current) {
        setItems((previous) => [...previous, ...page.items]);
        setNext(page.next);
      }
    } catch (error) {
      console.error(error);
    } finally {
      busy.current = false;
    }
  }, [next, project, states]);

  return {
    projects,
    items,
    loaded,
    hasMore: next !== null,
    loadMore,
    reloadProjects: () => reload({ projects: true, sessions: false }),
  };
}
