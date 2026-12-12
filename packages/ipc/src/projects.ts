import { invoke } from "@tauri-apps/api/core";

import type { Project, ProjectId } from "./bindings";

/** The folders the user works in. */
export const projects = {
  list: () => invoke<Project[]>("list_projects"),
  /** Only those whose folder is still on disk. */
  listAvailable: () => invoke<Project[]>("list_available_projects"),
  add: (path: string) => invoke<Project>("add_project", { path }),
  /** Creates a folder inside `parent`. */
  create: (parent: string, name: string, initGit: boolean) =>
    invoke<Project>("create_project", { parent, name, initGit }),
  /** Forgets the project and its history. Files are not touched. */
  remove: (id: ProjectId) => invoke<void>("remove_project", { id }),
};
