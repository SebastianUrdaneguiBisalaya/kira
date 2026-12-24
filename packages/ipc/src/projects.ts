import { invoke } from "@tauri-apps/api/core";

import type { LeftoverWorktree, Project, ProjectId, Removal } from "./bindings";

/** The folders the user works in. */
export const projects = {
  list: () => invoke<Project[]>("list_projects"),
  /** Only those whose folder is still on disk. */
  listAvailable: () => invoke<Project[]>("list_available_projects"),
  add: (path: string) => invoke<Project>("add_project", { path }),
  /** Creates a folder inside `parent`. */
  create: (parent: string, name: string, initGit: boolean) =>
    invoke<Project>("create_project", { parent, name, initGit }),
  /** Forgets the project, its history and its sessions' worktrees. Its folder is not touched. */
  remove: (id: ProjectId, removal: Removal) => invoke<void>("remove_project", { id, removal }),
  /** Worktrees Kira created that no session uses anymore. */
  leftovers: () => invoke<LeftoverWorktree[]>("leftover_worktrees"),
  /** Only pass `discardChanges` after the user confirmed it. */
  removeLeftover: (path: string, removal: Removal) =>
    invoke<void>("remove_leftover_worktree", { path, removal }),
};
