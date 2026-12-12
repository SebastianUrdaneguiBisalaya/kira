/** The notifications center: what happened while the user looked elsewhere. In memory only. */
import { create } from "zustand";

import type { ProjectId, SessionId } from "@kira/ipc";

/** What a notification is about, and where it leads. */
export type Target =
  | { kind: "session"; sessionId: SessionId; state: "waiting" | "done" }
  | {
      kind: "issue" | "pull";
      projectId: ProjectId;
      number: number;
      /** `passed` is set when the checks of a pull request finished. */
      passed?: boolean;
    };

export interface Notification {
  id: number;
  title: string;
  target: Target;
  /** Milliseconds since the Unix epoch. */
  at: number;
  read: boolean;
}

/** Older ones are dropped, so the list never grows without bound. */
const LIMIT = 50;

interface NotificationsState {
  items: Notification[];
  /** Adds one, newest first, unread. */
  add: (title: string, target: Target) => void;
  markRead: (id: number) => void;
  markAllRead: () => void;
}

let next = 0;

export const useNotifications = create<NotificationsState>()((set) => ({
  items: [],
  add: (title, target) =>
    set((state) => ({
      items: [{ id: next++, title, target, at: Date.now(), read: false }, ...state.items].slice(
        0,
        LIMIT,
      ),
    })),
  markRead: (id) =>
    set((state) => ({
      items: state.items.map((item) => (item.id === id ? { ...item, read: true } : item)),
    })),
  markAllRead: () =>
    set((state) => ({ items: state.items.map((item) => ({ ...item, read: true })) })),
}));
