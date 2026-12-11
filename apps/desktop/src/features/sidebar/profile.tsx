import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { github } from "@kira/ipc";
import type { Profile as GitHubProfile } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";

/** The signed-in GitHub user, at the foot of the sidebar. Nothing if `gh` is not signed in. */
export function Profile() {
  const [profile, setProfile] = useState<GitHubProfile | null>(null);
  const [picture, setPicture] = useState<string | null>(null);

  useOnMount(async () => {
    try {
      const [found, image] = await Promise.all([github.profile(), github.avatar()]);
      setProfile(found);
      setPicture(image);
    } catch {
      // Not signed in, or offline: the sidebar simply has no profile.
    }
  });

  if (!profile) {
    return null;
  }
  const name = profile.name ?? profile.login;
  return (
    <div className="flex items-center gap-2 border-t pt-2">
      <Avatar size="sm">
        {picture && <AvatarImage src={picture} alt="" />}
        <AvatarFallback>{name.slice(0, 1).toUpperCase()}</AvatarFallback>
      </Avatar>
      <span className="truncate text-sm">{name}</span>
    </div>
  );
}
