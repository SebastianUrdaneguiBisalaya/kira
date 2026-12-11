import { invoke } from "@tauri-apps/api/core";

import type {
  Branch,
  Diff,
  FileChange,
  Removal,
  Selection,
  Status,
  Tools,
  UploadPreview,
  Worktree,
} from "./bindings";

/** Git in a project folder or worktree. */
export const git = {
  /** Whether `git` and `gh` are installed, and `gh` signed in. */
  tools: () => invoke<Tools>("developer_tools"),
  init: (dir: string) => invoke<void>("git_init", { dir }),
  status: (dir: string) => invoke<Status>("git_status", { dir }),
  diff: (dir: string, change: FileChange) => invoke<Diff>("git_diff", { dir, change }),
  /** Resolves to the new commit's id. */
  commit: (dir: string, message: string, selection: Selection) =>
    invoke<string>("git_commit", { dir, message, selection }),
  branches: (dir: string) => invoke<Branch[]>("git_branches", { dir }),
  createBranch: (dir: string, name: string) => invoke<void>("git_create_branch", { dir, name }),
  worktrees: (dir: string) => invoke<Worktree[]>("git_worktrees", { dir }),
  /** Only pass `discardChanges` after the user confirmed it. */
  removeWorktree: (dir: string, path: string, removal: Removal) =>
    invoke<void>("git_remove_worktree", { dir, path, removal }),
  uploadPreview: (dir: string) => invoke<UploadPreview>("git_upload_preview", { dir }),
  publish: (dir: string) => invoke<void>("git_publish", { dir }),
};
