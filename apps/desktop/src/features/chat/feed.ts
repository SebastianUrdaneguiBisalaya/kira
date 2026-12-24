/** Hands the agent's events to the chat store once per frame, so a fast stream does not render per token. */
import type { AgentEvent, GuestUpdate, SessionId } from "@kira/ipc";

import { useChat } from "./store";

/** Events waiting for the next frame. Bounded by what arrives in one frame. */
let queue: [SessionId, AgentEvent][] = [];
/** The same for what guest agents do. */
let guests: [SessionId, GuestUpdate][] = [];
let scheduled = false;

function flush() {
  scheduled = false;
  const batch = queue;
  queue = [];
  const updates = guests;
  guests = [];
  const { apply, applyGuest } = useChat.getState();
  for (const [id, event] of batch) {
    apply(id, event);
  }
  for (const [id, update] of updates) {
    applyGuest(id, update);
  }
}

function schedule() {
  if (!scheduled) {
    scheduled = true;
    requestAnimationFrame(flush);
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
  schedule();
}

/** Queues what a guest agent did, joining consecutive text like `enqueueEvent`. */
export function enqueueGuest(id: SessionId, update: GuestUpdate) {
  const last = guests.at(-1);
  if (last && last[0] === id && last[1].type === "text" && update.type === "text") {
    last[1] = { type: "text", text: last[1].text + update.text };
  } else {
    guests.push([id, update]);
  }
  schedule();
}
