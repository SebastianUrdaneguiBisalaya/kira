import { useEffect, useState } from "react";

import { projects, sessions } from "@kira/ipc";
import type { Project, ProjectId, SessionId, SessionRecord, Workspace } from "@kira/ipc";

import { useSessions } from "../sessions/store";

/** The session's settings and folder, and a way to show a change the user just made. */
export function useSessionRecord(id: SessionId | null) {
  const [loaded, setLoaded] = useState<SessionRecord | null>(null);
  useEffect(() => {
    if (!id) {
      return undefined;
    }
    let cancelled = false;
    sessions.get(id).then(
      (record) => {
        if (!cancelled) {
          setLoaded(record);
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      cancelled = true;
    };
  }, [id]);
  return [loaded?.id === id ? loaded : null, setLoaded] as const;
}

/** The projects a new session can start in, read again whenever a session changes. */
export function useProjectList() {
  const [list, setList] = useState<Project[]>([]);
  useEffect(() => {
    let cancelled = false;
    const read = () => {
      projects.listAvailable().then(
        (found) => {
          if (!cancelled) {
            setList(found);
          }
          return undefined;
        },
        (error: unknown) => console.error(error),
      );
    };
    read();
    const unsubscribe = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        read();
      }
    });
    return () => {
      cancelled = true;
      unsubscribe();
    };
  }, []);
  return list;
}

/** Where the backend suggests a new session in `project` should work: its folder or a worktree. */
export function useSuggestedWorkspace(project: ProjectId | null) {
  const [found, setFound] = useState<{ project: ProjectId; workspace: Workspace } | null>(null);
  useEffect(() => {
    if (!project) {
      return undefined;
    }
    let cancelled = false;
    sessions.suggestedWorkspace(project).then(
      (workspace) => {
        if (!cancelled) {
          setFound({ project, workspace });
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      cancelled = true;
    };
  }, [project]);
  return found?.project === project ? found.workspace : null;
}
