/** What Kira tells the user inside the app: one toast per thing, with a button that leads to it. */
import type { ReactNode } from "react";

import type { ProjectId, SessionId } from "@kira/ipc";
import { toast } from "@kira/ui/lib/toast";

/** Toasts shown at once; the older ones wait behind and come back as these close. */
export const VISIBLE = 3;

/** How long a toast is shown, enough to read it and reach its button. */
const DURATION = 8_000;
const TICK = 250;

/** The user is pointing at the toasts, or going through them with the keyboard. */
const IN_USE = "[data-sonner-toaster]:is(:hover, :has(:focus-visible))";

interface Shown {
  projectId: ProjectId;
  /** Milliseconds until it closes, or `Infinity` if only the user closes it. */
  left: number;
}

const shown = new Map<string, Shown>();
let timer: ReturnType<typeof setInterval> | undefined;

/**
 * Counts down the toasts the user can see. Sonner pauses its own countdown only when the window
 * is hidden, not when another app is in front, so its toasts are given no duration.
 */
function tick() {
  const open = toast.getToasts().map((item) => String(item.id));
  for (const id of shown.keys()) {
    if (!open.includes(id)) {
      shown.delete(id);
    }
  }
  if (shown.size === 0) {
    clearInterval(timer);
    timer = undefined;
    return;
  }
  if (!document.hasFocus() || document.querySelector(IN_USE)) {
    return;
  }
  // The newest come last.
  for (const id of open.slice(-VISIBLE)) {
    const item = shown.get(id);
    if (item) {
      item.left -= TICK;
      if (item.left <= 0) {
        toast.dismiss(id);
      }
    }
  }
}

export interface Notice {
  /** A later notice with the same id takes the place of this one. */
  id: string;
  projectId: ProjectId;
  kind: "info" | "success" | "warning" | "error";
  title: string;
  description?: ReactNode;
  /** Without it, the description brings its own buttons. */
  action?: { label: string; onClick: () => void };
  /** Stays until the user acts on it. */
  stays?: boolean;
}

export function notice({ id, projectId, kind, title, description, action, stays }: Notice) {
  toast[kind](title, {
    id,
    description,
    action,
    duration: Infinity,
    classNames: { title: "line-clamp-2", content: "min-w-0 flex-1" },
  });
  shown.set(id, { projectId, left: stays ? Infinity : DURATION });
  timer ??= setInterval(tick, TICK);
}

export const sessionNotice = (id: SessionId) => `session:${id}`;

export const isSessionShown = (id: SessionId) => shown.has(sessionNotice(id));

/** Closes a toast, if it is shown. */
export function dismiss(id: string) {
  if (shown.has(id)) {
    toast.dismiss(id);
  }
}

/** Closes the toast of a session: it was opened, answered or deleted. */
export const dismissSession = (id: SessionId) => dismiss(sessionNotice(id));

/** Closes the toasts of a project that was removed. */
export function dismissProject(projectId: ProjectId) {
  for (const [id, item] of shown) {
    if (item.projectId === projectId) {
      toast.dismiss(id);
    }
  }
}
