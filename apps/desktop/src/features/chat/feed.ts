/** Hands the agent's events to the chat store once per frame, so a fast stream does not render per token. */
import type { AgentEvent, SessionId } from "@kira/ipc";

import { useChat } from "./store";

/** Events waiting for the next frame. Bounded by what arrives in one frame. */
let queue: [SessionId, AgentEvent][] = [];
let scheduled = false;

function flush() {
  scheduled = false;
  const batch = queue;
  queue = [];
  const { apply } = useChat.getState();
  for (const [id, event] of batch) {
    apply(id, event);
  }
}

/** Queues an event. Consecutive text of the same kind is joined, so one frame applies one update. */
export function enqueueEvent(id: SessionId, event: AgentEvent) {
  const last = queue.at(-1);
  if (
    last &&
    last[0] === id &&
    (event.type === "textDelta" || event.type === "reasoningDelta") &&
    last[1].type === event.type
  ) {
    last[1] = { ...event, text: (last[1] as typeof event).text + event.text };
  } else {
    queue.push([id, event]);
  }
  if (!scheduled) {
    scheduled = true;
    requestAnimationFrame(flush);
  }
}
