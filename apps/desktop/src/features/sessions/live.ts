/** What the header and the status bar show of the open session. One hook keeps it up to date. */
import { create } from "zustand";

import { git } from "@kira/ipc";
import type { FileChange, Overlap, Project, SessionRecord } from "@kira/ipc";

interface Live {
  session: SessionRecord | null;
  project: Project | null;
  /** The branch checked out now, which the agent may have changed. */
  branch: string | null;
  /** Files that differ from the last commit in the working folder. */
  changes: FileChange[];
  /** There are more changes than the ones listed. */
  truncated: boolean;
  /** The branch has at least one commit. */
  hasCommits: boolean;
  /** The remote branch it tracks; `null` if it was never published. */
  upstream: string | null;
  ahead: number;
  behind: number;
  /** Other sessions that changed the same files in another folder. */
  overlaps: Overlap[];
  /** Sessions working, in all projects. */
  running: number;
}

export const useLive = create<Live>()(() => ({
  session: null,
  project: null,
  branch: null,
  changes: [],
  truncated: false,
  hasCommits: false,
  upstream: null,
  ahead: 0,
  behind: 0,
  overlaps: [],
  running: 0,
}));

const empty = {
  branch: null,
  changes: [],
  truncated: false,
  hasCommits: false,
  upstream: null,
  ahead: 0,
  behind: 0,
};

/** What `useLive` holds when no folder is open. */
export const noStatus = empty;

/**
 * Reads the git state of `dir` into the store. Call it after something changed the repository; the
 * result is dropped if another session was opened in the meantime.
 */
export async function refreshStatus(dir: string) {
  const own = () => useLive.getState().session?.workingDir === dir;
  try {
    const status = await git.status(dir);
    if (own()) {
      useLive.setState({
        branch: status.branch,
        changes: status.changes,
        truncated: status.truncated,
        hasCommits: status.hasCommits,
        upstream: status.upstream,
        ahead: status.ahead,
        behind: status.behind,
      });
    }
  } catch {
    if (own()) {
      useLive.setState(empty);
    }
  }
}
