/** Hands what the agents do to the chat store once per frame, so a fast stream does not render per token. */
import type { AgentEvent, SessionId, TaskSummary } from "@kira/ipc";

import { useChat } from "./store";

/** How long an event waits, at most: a window that is covered or hidden gets no frames. */
const LONGEST_WAIT_MS = 250;
/** How many wait, at most: the system also slows down the timers of a hidden window. */
const LONGEST_QUEUE = 500;

/** Events and tasks waiting for the next frame, in order. */
let queue: ({ id: SessionId; event: AgentEvent } | { id: SessionId; task: TaskSummary })[] = [];
let scheduled: { frame: number; timer: number } | null = null;

/** Applies what waits now. What changes a chat in another way calls it first, to keep the order. */
export function flushFeed() {
  if (scheduled) {
    cancelAnimationFrame(scheduled.frame);
    window.clearTimeout(scheduled.timer);
    scheduled = null;
  }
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
  if (queue.length >= LONGEST_QUEUE) {
    flushFeed();
    return;
  }
  scheduled ??= {
    frame: requestAnimationFrame(flushFeed),
    timer: window.setTimeout(flushFeed, LONGEST_WAIT_MS),
  };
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
