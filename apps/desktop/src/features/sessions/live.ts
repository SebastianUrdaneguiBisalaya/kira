/** What the header and the status bar show of the open session. One hook keeps it up to date. */
import { create } from "zustand";

import type { FileChange, Project, SessionRecord } from "@kira/ipc";

interface Live {
  session: SessionRecord | null;
  project: Project | null;
  /** The branch checked out now, which the agent may have changed. */
  branch: string | null;
  /** Files that differ from the last commit in the working folder. */
  changes: FileChange[];
  /** There are more changes than the ones listed. */
  truncated: boolean;
  /** Sessions working, in all projects. */
  running: number;
}

export const useLive = create<Live>()(() => ({
  session: null,
  project: null,
  branch: null,
  changes: [],
  truncated: false,
  running: 0,
}));
