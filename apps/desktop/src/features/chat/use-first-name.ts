import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { github } from "@kira/ipc";

/** Read once: the greeting must not ask GitHub again each time the empty state shows. */
let found: Promise<string | null> | undefined;

function readFirstName() {
  found ??= github.profile().then(
    (profile) => (profile.name ?? profile.login).trim().split(/\s+/)[0] ?? null,
    // Not signed in, or offline: the greeting just has no name.
    () => null,
  );
  return found;
}

/** The first name of the signed-in GitHub user, or `null` while it is read or if there is none. */
export function useFirstName() {
  const [name, setName] = useState<string | null>(null);
  useOnMount(async () => {
    setName(await readFirstName());
  });
  return name;
}
