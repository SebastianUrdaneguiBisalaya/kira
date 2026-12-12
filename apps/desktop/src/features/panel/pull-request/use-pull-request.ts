import { useCallback, useEffect, useState } from "react";

import { github } from "@kira/ipc";
import type { PullRequestDetail } from "@kira/ipc";

import { useChat } from "../../chat/store";
import { useLive } from "../../sessions/live";

/**
 * The pull request of the session's branch with its text, comments and checks. `null` means the
 * branch has none; `undefined` means not known yet, or GitHub cannot be reached. It is read again
 * after the branch is pushed, when the agent finishes a turn (it may have opened one itself) and
 * when the window gets the focus back (it may have been opened on GitHub).
 */
export function usePullRequest(dir: string, branch: string | null) {
  const [detail, setDetail] = useState<PullRequestDetail | null | undefined>(undefined);

  const read = useCallback(async () => {
    if (!branch) {
      return undefined;
    }
    const target = { kind: "folder", path: dir } as const;
    try {
      const found = await github.pullRequestOfBranch(target, branch);
      return found ? await github.pullRequest(target, found.number) : null;
    } catch (error) {
      // Not on GitHub, signed out or offline: there is simply nothing to show.
      console.error(error);
      return undefined;
    }
  }, [dir, branch]);

  useEffect(() => {
    let current = true;
    const load = () =>
      read().then((found) => {
        if (current) {
          setDetail(found);
        }
        return undefined;
      });
    void load();
    // A push can open or change it.
    const unsubscribe = useLive.subscribe((state, previous) => {
      if (state.ahead !== previous.ahead || state.upstream !== previous.upstream) {
        void load();
      }
    });
    const unsubscribeChat = useChat.subscribe((state, previous) => {
      const id = useLive.getState().session?.id;
      if (id && previous.chats[id]?.state === "working" && state.chats[id]?.state !== "working") {
        void load();
      }
    });
    window.addEventListener("focus", load);
    return () => {
      current = false;
      unsubscribe();
      unsubscribeChat();
      window.removeEventListener("focus", load);
    };
  }, [read]);

  const reload = useCallback(async () => setDetail(await read()), [read]);
  return { detail, reload };
}
