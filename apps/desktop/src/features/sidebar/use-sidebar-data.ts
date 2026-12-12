import { useCallback, useEffect, useState } from "react";

import { usePagedList } from "#hooks/use-paged-list";
import { projects as projectsApi, sessions } from "@kira/ipc";
import type { Project, ProjectId, SessionCursor } from "@kira/ipc";

import { useSessions } from "../sessions/store";
import { useSidebar } from "./store";

const PAGE = 50;

/** The projects and the sessions the sidebar lists, read by pages and kept up to date. */
export function useSidebarData() {
  const project = useSidebar((state) => state.project);
  const states = useSidebar((state) => state.states);
  const [projects, setProjects] = useState<Project[]>([]);
  const [available, setAvailable] = useState<Project[]>([]);
  const [counts, setCounts] = useState<Record<ProjectId, number>>({});

  const fetchPage = useCallback(
    (after: SessionCursor | null) =>
      sessions.list({ projectId: project, states, after, limit: PAGE }),
    [project, states],
  );
  const list = usePagedList(fetchPage);
  const { reload } = list;

  const readProjects = useCallback(() => {
    Promise.all([projectsApi.list(), projectsApi.listAvailable(), sessions.counts(states)]).then(
      ([found, present, perProject]) => {
        setProjects(found);
        setAvailable(present);
        setCounts(Object.fromEntries(perProject.map((item) => [item.projectId, item.count])));
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  }, [states]);

  useEffect(() => {
    readProjects();
    // A session changed anywhere: read again.
    return useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        readProjects();
        reload();
      }
    });
  }, [readProjects, reload]);

  return {
    projects: project ? projects.filter((item) => item.id === project) : projects,
    allProjects: projects,
    availableProjects: available,
    counts,
    items: list.items,
    loaded: list.loaded,
    hasMore: list.hasMore,
    loadMore: list.loadMore,
  };
}
