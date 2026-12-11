import { invoke } from "@tauri-apps/api/core";

import type { Editor } from "./bindings";

/** The user's code editors. */
export const editors = {
  list: () => invoke<Editor[]>("list_editors"),
  /** Opens a project or worktree folder. */
  open: (editor: string, dir: string) => invoke<void>("open_in_editor", { editor, dir }),
};
