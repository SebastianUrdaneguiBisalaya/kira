/** Hands what the agents do to the chat store once per frame, so a fast stream does not render per token. */
import type { AgentEvent, SessionId, TaskSummary } from "@kira/ipc";

import { useChat } from "./store";

/** Events and tasks waiting for the next frame, in order. Bounded by what arrives in one frame. */
let queue: ({ id: SessionId; event: AgentEvent } | { id: SessionId; task: TaskSummary })[] = [];
let scheduled = false;

function flush() {
  scheduled = false;
  const batch = queue;
  queue = [];
  const { apply, applyTask } = useChat.getState();
  for (const item of batch) {
    if ("task" in item) {
      applyTask(item.id, item.task);
    } else {
      apply(item.id, item.event);
    }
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
    last?.id === id &&
    "event" in last &&
    (event.type === "textDelta" || event.type === "reasoningDelta") &&
    last.event.type === event.type
  ) {
    last.event = { ...event, text: last.event.text + event.text };
  } else {
    queue.push({ id, event });
  }
  schedule();
}

/** Queues a task that started or ended, after what the agent did before. */
export function enqueueTask(id: SessionId, task: TaskSummary) {
  queue.push({ id, task });
  schedule();
}
