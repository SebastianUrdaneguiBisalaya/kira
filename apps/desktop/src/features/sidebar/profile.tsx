import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { github } from "@kira/ipc";
import type { Profile as GitHubProfile } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";
import { Skeleton } from "@kira/ui/components/skeleton";

/** The signed-in GitHub user, at the foot of the sidebar. Nothing if `gh` is not signed in. */
export function Profile() {
  const [profile, setProfile] = useState<GitHubProfile | null>(null);
  const [picture, setPicture] = useState<string | null>(null);
  const [settled, setSettled] = useState(false);

  useOnMount(async () => {
    try {
      const [found, image] = await Promise.all([github.profile(), github.avatar()]);
      setProfile(found);
      setPicture(image);
    } catch {
      // Not signed in, or offline: the sidebar simply has no profile.
    }
    setSettled(true);
  });

  if (!settled) {
    return (
      <div className="flex items-center gap-2 border-t pt-2" aria-hidden="true">
        <Skeleton className="size-6 rounded-full" />
        <Skeleton className="h-3 w-28" />
      </div>
    );
  }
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
      <span className="truncate text-xs">{name}</span>
    </div>
  );
}
