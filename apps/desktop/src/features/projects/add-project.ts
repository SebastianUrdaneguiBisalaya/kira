import { useCallback } from "react";

import { dialogs, projects } from "@kira/ipc";

import { text } from "../preferences/store";
import { useStartNew } from "../sessions/navigation";
import { useSessions } from "../sessions/store";

/**
 * Returns what asks for a folder, adds it as a project and opens a new session in it. Lists read
 * again when it is done. Stable.
 */
export function useAddProject() {
  const startNew = useStartNew();
  return useCallback(async () => {
    const path = await dialogs.pickFolder(text("sidebar.addProject.pick"));
    if (typeof path !== "string") {
      return;
    }
    try {
      const project = await projects.add(path);
      useSessions.getState().touch();
      startNew(project.id);
    } catch (error) {
      console.error(error);
    }
  }, [startNew]);
}
