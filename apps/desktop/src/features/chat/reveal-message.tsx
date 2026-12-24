import { useSearch } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import type { SessionId } from "@kira/ipc";
import { useMessageScroller } from "@kira/ui/components/message-scroller";

import { useOpenSession } from "../sessions/navigation";
import { useChat } from "./store";

/** Goes to the message the route asks for, loading the history up to it. Draws nothing. */
export function RevealMessage({ id }: { id: SessionId }) {
  const message = useSearch({ strict: false, select: (search) => search.message ?? null });
  const reveal = useChat((state) => state.reveal);
  const { scrollToMessage } = useMessageScroller();
  const openSession = useOpenSession();
  // The item to scroll to, set once it is in the timeline. A new object each time it is asked for.
  const [found, setFound] = useState<{ key: string } | null>(null);
  const shown = useRef<typeof found>(null);

  useEffect(() => {
    if (message === null) {
      return undefined;
    }
    let current = true;
    reveal(id, message)
      .catch((error: unknown) => {
        console.error(error);
        return null;
      })
      .then((key) => {
        if (current) {
          setFound(key === null ? null : { key });
          // Asking for the same message again must work.
          openSession(id, undefined, true);
        }
        return undefined;
      });
    return () => {
      current = false;
    };
  }, [id, message, reveal, openSession]);

  useEffect(() => {
    if (found && shown.current !== found) {
      shown.current = found;
      scrollToMessage(found.key, { align: "start" });
    }
  }, [found, scrollToMessage]);

  return null;
}
