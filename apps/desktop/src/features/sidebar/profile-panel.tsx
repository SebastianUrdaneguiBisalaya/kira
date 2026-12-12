import { useEffect, useState } from "react";

import { github } from "@kira/ipc";
import type { Contributions, Profile } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";

import { ContributionHeatmap, ContributionSkeleton } from "./contribution-heatmap";

/**
 * What the profile popover holds: who the user is and their contributions of the year. Mounted when
 * the popover opens, so nothing is read before.
 */
export function ProfilePanel({ profile, picture }: { profile: Profile; picture: string | null }) {
  const [contributions, setContributions] = useState<Contributions | null>(null);
  const [failed, setFailed] = useState(false);
  const name = profile.name ?? profile.login;

  useEffect(() => {
    let current = true;
    github.contributions().then(
      (found) => {
        if (current) {
          setContributions(found);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed(true);
        }
      },
    );
    return () => {
      current = false;
    };
  }, []);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <Avatar size="lg">
          {picture && <AvatarImage src={picture} alt="" />}
          <AvatarFallback>{name.slice(0, 1).toUpperCase()}</AvatarFallback>
        </Avatar>
        <div className="min-w-0">
          <p className="truncate text-sm font-medium">{name}</p>
          <p className="truncate text-xs text-muted-foreground">@{profile.login}</p>
        </div>
      </div>
      {profile.bio && <p className="text-xs">{profile.bio}</p>}
      {contributions ? (
        <ContributionHeatmap contributions={contributions} />
      ) : (
        !failed && <ContributionSkeleton />
      )}
    </div>
  );
}
