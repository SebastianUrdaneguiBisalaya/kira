import { useEffect } from "react";

import { sessions } from "@kira/ipc";
import type { Overlap, SessionId, SessionRecord } from "@kira/ipc";

import { notice } from "../notifications/toasts";
import { text } from "../preferences/store";
import { useLive } from "./live";
import { useOpenSession } from "./navigation";
import { useSessions } from "./store";

/** Waits for the agents to settle: comparing folders runs git in each. */
const DELAY = 1_500;

const pairOf = (one: SessionId, other: SessionId) =>
  one < other ? `${one}:${other}` : `${other}:${one}`;

/** Pairs of sessions already told, until Kira quits. */
const told = new Set<string>();

function tell(session: SessionRecord, overlap: Overlap, open: (id: SessionId) => void) {
  const pair = pairOf(session.id, overlap.session);
  if (told.has(pair)) {
    return;
  }
  told.add(pair);
  const more = overlap.files.length - 1;
  const file = overlap.files[0] ?? "";
  notice({
    id: `overlap:${pair}`,
    projectId: session.projectId,
    kind: "warning",
    title: text("notifications.overlap", { title: overlap.title }),
    description: more > 0 ? text("notifications.overlap.files", { file, count: more }) : file,
    action: { label: text("notifications.openSession"), onClick: () => open(overlap.session) },
  });
}

/**
 * Looks for other sessions that change the same files as the open one, when it is opened and after
 * any session starts or stops working, and tells the user once for each. Mount it once.
 */
export function useOverlaps() {
  const session = useLive((state) => state.session);
  const id = session?.id ?? null;
  const open = useOpenSession();

  useEffect(() => {
    useLive.setState({ overlaps: [] });
    if (!id) {
      return;
    }
    let current = true;
    let reading = false;
    let again = false;
    const read = async () => {
      // One at a time: what changes meanwhile is read right after.
      if (reading) {
        again = true;
        return;
      }
      reading = true;
      try {
        const overlaps = await sessions.overlaps(id);
        const now = useLive.getState().session;
        if (current && now?.id === id) {
          useLive.setState({ overlaps });
          for (const overlap of overlaps) {
            tell(now, overlap, open);
          }
        }
      } catch (error) {
        console.error(error);
      } finally {
        reading = false;
        if (again && current) {
          again = false;
          void read();
        }
      }
    };
    let timer = setTimeout(() => void read(), DELAY);
    const unsubscribe = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        clearTimeout(timer);
        timer = setTimeout(() => void read(), DELAY);
      }
    });
    return () => {
      current = false;
      clearTimeout(timer);
      unsubscribe();
    };
  }, [id, open]);
}
