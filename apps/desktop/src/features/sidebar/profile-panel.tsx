import { useEffect, useState } from "react";

import { projects as projectsApi, github } from "@kira/ipc";
import type { Contributions, Profile, Project } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";

import { useLive } from "../sessions/live";
import { ContributionHeatmap, ContributionSkeleton } from "./contribution-heatmap";
import { RecentCommits } from "./recent-commits";
import { useSidebar } from "./store";

/**
 * What the profile popover holds: who the user is, their contributions of the year and the latest
 * commits of the selected project. Mounted when the popover opens, so nothing is read before.
 */
export function ProfilePanel({ profile, picture }: { profile: Profile; picture: string | null }) {
  const filter = useSidebar((state) => state.project);
  const open = useLive((state) => state.project?.id ?? null);
  const [contributions, setContributions] = useState<Contributions | null>(null);
  const [failed, setFailed] = useState(false);
  const [projects, setProjects] = useState<Project[]>([]);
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
    projectsApi.list().then(
      (found) => {
        if (current) {
          setProjects(found);
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      current = false;
    };
  }, []);

  // The project the sidebar is narrowed to, else the one of the open session, else the first.
  const project = projects.find((item) => item.id === (filter ?? open)) ?? projects[0] ?? null;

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
      {project && <RecentCommits key={project.id} dir={project.path} />}
    </div>
  );
}
