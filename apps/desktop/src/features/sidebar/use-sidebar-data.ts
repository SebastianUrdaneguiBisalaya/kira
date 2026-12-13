import { useCallback, useEffect, useState } from "react";

import { usePagedList } from "#hooks/use-paged-list";
import { sessions } from "@kira/ipc";
import type { ProjectId, SessionCursor } from "@kira/ipc";

import { useProjects } from "../projects/store";
import { useSessions } from "../sessions/store";
import { useSidebar } from "./store";

const PAGE = 50;

/** The projects and the sessions the sidebar lists, read by pages and kept up to date. */
export function useSidebarData() {
  const project = useSidebar((state) => state.project);
  const states = useSidebar((state) => state.states);
  const projects = useProjects((state) => state.all);
  const available = useProjects((state) => state.available);
  const projectsLoaded = useProjects((state) => state.loaded);
  const [counts, setCounts] = useState<Record<ProjectId, number>>({});

  const fetchPage = useCallback(
    (after: SessionCursor | null) =>
      sessions.list({ projectId: project, states, after, limit: PAGE }),
    [project, states],
  );
  const list = usePagedList(fetchPage);
  const { reload } = list;

  const readCounts = useCallback(() => {
    sessions.counts(states).then(
      (perProject) => {
        setCounts(Object.fromEntries(perProject.map((item) => [item.projectId, item.count])));
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  }, [states]);

  useEffect(() => {
    readCounts();
    // A session changed anywhere: read again.
    return useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        readCounts();
        reload();
      }
    });
  }, [readCounts, reload]);

  return {
    projects: project ? projects.filter((item) => item.id === project) : projects,
    allProjects: projects,
    availableProjects: available,
    counts,
    items: list.items,
    loaded: list.loaded && projectsLoaded,
    hasMore: list.hasMore,
    loadMore: list.loadMore,
  };
}
