import { useEffect } from "react";

import { git, projects, sessions } from "@kira/ipc";

import { useChat } from "../chat/store";
import { useLive } from "./live";
import { useSelectedSession } from "./navigation";
import { useSessions } from "./store";
import { useSession } from "./use-session";

/** Waits for the agent to settle before asking git again. */
const BRANCH_DELAY = 400;

/**
 * Keeps `useLive` in step with the open session: its record, its project, the branch checked out
 * now and the sessions working. Mount it once.
 */
export function useLiveSession() {
  const selected = useSelectedSession();
  const session = useSession(selected);
  const projectId = session?.projectId ?? null;
  const workingDir = session?.workingDir ?? null;

  useEffect(() => {
    useLive.setState({ session });
  }, [session]);

  useEffect(() => {
    if (!projectId) {
      useLive.setState({ project: null });
      return;
    }
    let current = true;
    projects.list().then(
      (found) =>
        current &&
        useLive.setState({ project: found.find((item) => item.id === projectId) ?? null }),
      (error: unknown) => console.error(error),
    );
    return () => {
      current = false;
    };
  }, [projectId]);

  // The agent can switch branch with a command, so read again after what it did.
  useEffect(() => {
    if (!selected || !workingDir) {
      useLive.setState({ branch: null, changes: [], truncated: false });
      return;
    }
    let current = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = () =>
      git.status(workingDir).then(
        (status) =>
          current &&
          useLive.setState({
            branch: status.branch,
            changes: status.changes,
            truncated: status.truncated,
          }),
        () => current && useLive.setState({ branch: null, changes: [], truncated: false }),
      );
    void read();
    const unsubscribe = useChat.subscribe((state, previous) => {
      const now = state.chats[selected];
      const before = previous.chats[selected];
      if (now?.items.length !== before?.items.length || now?.state !== before?.state) {
        clearTimeout(timer);
        timer = setTimeout(() => void read(), BRANCH_DELAY);
      }
    });
    return () => {
      current = false;
      clearTimeout(timer);
      unsubscribe();
    };
  }, [selected, workingDir]);

  useEffect(() => {
    const read = () =>
      sessions.counts(["working"]).then(
        (counts) =>
          useLive.setState({ running: counts.reduce((total, item) => total + item.count, 0) }),
        (error: unknown) => console.error(error),
      );
    void read();
    return useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        void read();
      }
    });
  }, []);
}
