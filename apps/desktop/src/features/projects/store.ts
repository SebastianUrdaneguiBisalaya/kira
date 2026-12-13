/** The projects every list and select shows, read once for all of them. */
import { create } from "zustand";

import { projects } from "@kira/ipc";
import type { Project } from "@kira/ipc";

interface ProjectsState {
  /** Every project, also those whose folder is gone. */
  all: Project[];
  /** Only those whose folder is still on disk. */
  available: Project[];
  /** False until the first read arrives. */
  loaded: boolean;
  load: () => Promise<void>;
}

/** Keeps the objects and the array already held when nothing changed, so nobody renders again. */
function merge(held: Project[], found: Project[]) {
  const next = found.map((project) => {
    const old = held.find((item) => item.id === project.id);
    return old && old.name === project.name && old.path === project.path ? old : project;
  });
  const same = next.length === held.length && next.every((item, index) => item === held[index]);
  return same ? held : next;
}

// Grows with every read, so a slow one never replaces a newer one.
let latest = 0;

export const useProjects = create<ProjectsState>()((set) => ({
  all: [],
  available: [],
  loaded: false,
  load: async () => {
    const request = ++latest;
    try {
      const [all, available] = await Promise.all([projects.list(), projects.listAvailable()]);
      if (request === latest) {
        set((state) => ({
          all: merge(state.all, all),
          available: merge(state.available, available),
          loaded: true,
        }));
      }
    } catch (error) {
      console.error(error);
    }
  },
}));
