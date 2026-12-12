import { useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { github } from "@kira/ipc";
import type { Profile as GitHubProfile } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";
import { Skeleton } from "@kira/ui/components/skeleton";

import { useText } from "../preferences/store";
import { ProfilePanel } from "./profile-panel";

/** The signed-in GitHub user, at the foot of the sidebar. Nothing if `gh` is not signed in. */
export function Profile() {
  const t = useText();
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
      <div className="border-t pt-2" aria-hidden="true">
        <div className="flex items-center gap-2 p-1">
          <Skeleton className="size-6 rounded-full" />
          <Skeleton className="h-3 w-28" />
        </div>
      </div>
    );
  }
  if (!profile) {
    return null;
  }
  const name = profile.name ?? profile.login;
  return (
    // The border is on the wrapper: on the button it would follow its rounded corners.
    <div className="border-t pt-2">
      <Popover>
        <PopoverTrigger
          aria-label={t("profile.open", { name })}
          className="flex w-full items-center gap-2 rounded-md p-1 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
        >
          <Avatar size="sm">
            {picture && <AvatarImage src={picture} alt="" />}
            <AvatarFallback>{name.slice(0, 1).toUpperCase()}</AvatarFallback>
          </Avatar>
          <span className="truncate text-xs">{name}</span>
        </PopoverTrigger>
        <PopoverContent side="top" align="start" className="w-[26rem] max-w-[calc(100vw-1rem)] p-3">
          <ProfilePanel profile={profile} picture={picture} />
        </PopoverContent>
      </Popover>
    </div>
  );
}
