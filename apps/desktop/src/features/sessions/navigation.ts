/** Which session is open, read from the route, and the ways to change it. */
import { useNavigate, useParams } from "@tanstack/react-router";
import { useCallback } from "react";

import type { SessionId } from "@kira/ipc";

/** The session open in the route, or `null` while starting a new one. */
export function useSelectedSession(): SessionId | null {
  return useParams({ strict: false, select: (params) => params.sessionId ?? null });
}

/** Opens a session. Stable, so it can be passed down without re-rendering. */
export function useOpenSession() {
  const navigate = useNavigate();
  return useCallback(
    (id: SessionId) => void navigate({ to: "/sessions/$sessionId", params: { sessionId: id } }),
    [navigate],
  );
}

/** Goes to the new-session page. Stable, so it can be passed down without re-rendering. */
export function useStartNew() {
  const navigate = useNavigate();
  return useCallback(() => void navigate({ to: "/" }), [navigate]);
}
