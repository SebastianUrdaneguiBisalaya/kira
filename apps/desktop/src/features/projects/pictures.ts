/** The picture of each project whose repository belongs to an organization that has one. */
import { create } from "zustand";

import { github } from "@kira/ipc";
import type { Project, ProjectId } from "@kira/ipc";

export const usePictures = create<Record<ProjectId, string>>()(() => ({}));

// Each project and each owner is looked for once while the app is open.
const asked = new Set<ProjectId>();
const owners = new Map<string, Promise<string | null>>();
let queue = Promise.resolve();

async function find({ id, path }: Project) {
  try {
    const [owner = ""] = (await github.fullName({ kind: "folder", path })).split("/");
    const found = owners.get(owner) ?? github.organizationPicture(owner);
    owners.set(owner, found);
    const picture = await found;
    if (picture) {
      usePictures.setState({ [id]: picture });
    }
  } catch {
    // Not on GitHub, not signed in or offline: the project keeps its initials.
  }
}

/** Looks for the pictures of new projects, one after another: each one starts `gh`. */
export function findPictures(projects: Project[]) {
  for (const project of projects) {
    if (!asked.has(project.id)) {
      asked.add(project.id);
      queue = queue.then(() => find(project));
    }
  }
}
