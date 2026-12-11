/** What the header and the status bar show of the open session. One hook keeps it up to date. */
import { create } from "zustand";

import type { Project, SessionRecord } from "@kira/ipc";

interface Live {
  session: SessionRecord | null;
  project: Project | null;
  /** The branch checked out now, which the agent may have changed. */
  branch: string | null;
  /** Sessions working, in all projects. */
  running: number;
}

export const useLive = create<Live>()(() => ({
  session: null,
  project: null,
  branch: null,
  running: 0,
}));
