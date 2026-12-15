/** The terminals of each session: their tabs, which one is shown, and whether the panel is open. */
import { create } from "zustand";

import type { ProjectId, SessionId } from "@kira/ipc";

/**
 * One terminal. The shell sets `title` through the terminal's own escape codes; `null` means it has
 * none, so the tab shows its number.
 */
export interface Tab {
  key: string;
  /** Position among the tabs the session opened, for the name it has until the shell sets one. */
  number: number;
  title: string | null;
}

/** What one session has open. */
export interface Group {
  projectId: ProjectId;
  /** The folder its terminals start in. */
  dir: string;
  tabs: Tab[];
  active: string;
}

interface TerminalState {
  open: boolean;
  /** Kept when the user switches session: only closing a tab or the session ends a terminal. */
  groups: Record<SessionId, Group>;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  /** Opens a terminal for the session, in `dir`, and shows it. */
  addTab: (session: SessionId, projectId: ProjectId, dir: string) => void;
  closeTab: (session: SessionId, key: string) => void;
  select: (session: SessionId, key: string) => void;
  retitle: (session: SessionId, key: string, title: string) => void;
  /** Forgets the terminals of a deleted session, which ends them. */
  dropSession: (session: SessionId) => void;
  /** Forgets the terminals of every session of a removed project. */
  dropProject: (project: ProjectId) => void;
}

let counter = 0;

export const useTerminals = create<TerminalState>()((set) => ({
  open: false,
  groups: {},

  setOpen: (open) => set({ open }),
  toggle: () => set((state) => ({ open: !state.open })),

  addTab: (session, projectId, dir) =>
    set((state) => {
      const group = state.groups[session];
      // One more than the highest still open: a number is not reused while its neighbours live,
      // and a session with no terminal starts again from 1.
      const number = Math.max(0, ...(group?.tabs.map((item) => item.number) ?? [])) + 1;
      const tab: Tab = { key: `terminal-${++counter}`, number, title: null };
      const next: Group = {
        projectId,
        dir,
        tabs: [...(group?.tabs ?? []), tab],
        active: tab.key,
      };
      return { groups: { ...state.groups, [session]: next } };
    }),

  closeTab: (session, key) =>
    set((state) => {
      const group = state.groups[session];
      if (!group) {
        return state;
      }
      const index = group.tabs.findIndex((tab) => tab.key === key);
      const tabs = group.tabs.filter((tab) => tab.key !== key);
      // The neighbour takes over when the shown one closes.
      const active =
        group.active === key ? (tabs[Math.min(index, tabs.length - 1)]?.key ?? "") : group.active;
      return { groups: { ...state.groups, [session]: { ...group, tabs, active } } };
    }),

  select: (session, key) =>
    set((state) => {
      const group = state.groups[session];
      return group ? { groups: { ...state.groups, [session]: { ...group, active: key } } } : state;
    }),

  retitle: (session, key, title) =>
    set((state) => {
      const group = state.groups[session];
      if (!group) {
        return state;
      }
      // A program that leaves, such as an agent CLI, may clear the title instead of restoring it.
      const tabs = group.tabs.map((tab) =>
        tab.key === key ? { ...tab, title: title.trim() || null } : tab,
      );
      return { groups: { ...state.groups, [session]: { ...group, tabs } } };
    }),

  dropSession: (session) =>
    set((state) => {
      const { [session]: dropped, ...rest } = state.groups;
      return dropped ? { groups: rest } : state;
    }),

  dropProject: (project) =>
    set((state) => ({
      groups: Object.fromEntries(
        Object.entries(state.groups).filter(([, group]) => group.projectId !== project),
      ),
    })),
}));
