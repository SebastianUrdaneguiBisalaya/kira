import { dialogs, projects } from "@kira/ipc";

import { text } from "../preferences/store";
import { useSessions } from "../sessions/store";

/** Asks for a folder and adds it as a project. Lists read again when it is done. */
export async function addProject() {
  const path = await dialogs.pickFolder(text("sidebar.addProject.pick"));
  if (typeof path !== "string") {
    return;
  }
  try {
    await projects.add(path);
    useSessions.getState().touch();
  } catch (error) {
    console.error(error);
  }
}
