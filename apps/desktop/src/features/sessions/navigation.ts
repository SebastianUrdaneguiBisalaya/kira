/** Which session is open, read from the route, and the ways to change it. */
import { useNavigate, useParams, useRouter, useSearch } from "@tanstack/react-router";
import { useCallback } from "react";

import type { ProjectId, SessionId } from "@kira/ipc";

import { useLive } from "./live";

/** The session open in the route, or `null` while starting a new one. */
export function useSelectedSession(): SessionId | null {
  return useParams({ strict: false, select: (params) => params.sessionId ?? null });
}

/** Opens a session, at one of its messages if given. `replace` leaves no step to go back to. Stable, so it can be passed down without re-rendering. */
export function useOpenSession() {
  const navigate = useNavigate();
  return useCallback(
    (id: SessionId, message?: number, replace = false) =>
      void navigate({
        to: "/sessions/$sessionId",
        params: { sessionId: id },
        search: { message },
        replace,
      }),
    [navigate],
  );
}

/** The project the new-session page was opened for, or `null` if none was asked. */
export function useNewSessionProject(): ProjectId | null {
  return useSearch({ strict: false, select: (search) => search.project ?? null });
}

/** Goes to the new-session page of a project. Stable, so it can be passed down without re-rendering. */
export function useStartNew() {
  const navigate = useNavigate();
  return useCallback(
    (project: ProjectId) => void navigate({ to: "/", search: { project } }),
    [navigate],
  );
}

/**
 * Goes to the new-session page for what the user is looking at: the open session's project, or the
 * one already chosen there. Stable.
 */
export function useStartNewHere() {
  const router = useRouter();
  return useCallback(() => {
    const project = useLive.getState().session?.projectId ?? router.state.location.search.project;
    void router.navigate({ to: "/", search: { project } });
  }, [router]);
}
