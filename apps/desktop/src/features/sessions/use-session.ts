import { useEffect, useState } from "react";

import { sessions } from "@kira/ipc";
import type { SessionId, SessionRecord } from "@kira/ipc";

import { useSessions } from "./store";

/** A session, read again whenever any session changes. `null` while unread or gone. */
export function useSession(id: SessionId | null) {
  const [found, setFound] = useState<SessionRecord | null>(null);

  useEffect(() => {
    if (!id) {
      return;
    }
    let current = true;
    const read = () =>
      sessions.get(id).then(
        (session) => current && setFound(session),
        () => current && setFound(null),
      );
    void read();
    const unsubscribe = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        void read();
      }
    });
    return () => {
      current = false;
      unsubscribe();
    };
  }, [id]);

  return id && found?.id === id ? found : null;
}
