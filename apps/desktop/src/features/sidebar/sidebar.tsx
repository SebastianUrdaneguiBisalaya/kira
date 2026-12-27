import { FolderPlusIcon, MessageSquareIcon, SearchIcon } from "lucide-react";

import { ShortcutHint } from "#components/shortcut-hint";
import { Button } from "@kira/ui/components/button";
import {
  Empty,
  EmptyContent,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@kira/ui/components/empty";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { usePalette } from "../palette/store";
import { useText } from "../preferences/store";
import { useAddProject } from "../projects/add-project";
import { useProjects } from "../projects/store";
import { Profile } from "./profile";
import { SessionList } from "./session-list";
import { SkeletonRows } from "./skeleton-rows";
import { Toolbar } from "./toolbar";
import { useSidebarData } from "./use-sidebar-data";

/** The left sidebar: where to start, how to narrow, and every session by state. */
export function Sidebar() {
  const t = useText();
  const addProject = useAddProject();
  const setPaletteOpen = usePalette((state) => state.setOpen);
  const projects = useProjects((state) => state.available);
  const noProjects = useProjects((state) => state.all.length === 0);
  const projectsLoaded = useProjects((state) => state.loaded);
  const { counts, active, done, tasks, loaded, hasMore, loadMore } = useSidebarData();

  const noSessions = counts !== null && counts.waiting + counts.working + counts.done === 0;

  return (
    <div className="flex h-full flex-col gap-2 p-2 text-xs">
      <Toolbar projects={projects} />
      <Tooltip>
        <TooltipTrigger
          render={
            <Button
              variant="ghost"
              size="sm"
              className="w-full justify-start bg-muted/50 text-muted-foreground"
              onClick={() => setPaletteOpen(true)}
            />
          }
        >
          <SearchIcon />
          {t("sidebar.search")}
        </TooltipTrigger>
        <TooltipContent side="bottom">
          {t("sidebar.search")}
          <ShortcutHint action="openPalette" />
        </TooltipContent>
      </Tooltip>
      {!counts || !loaded || !projectsLoaded ? (
        <SkeletonRows count={6} />
      ) : noProjects || noSessions ? (
        <Empty className="p-2">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              {noProjects ? <FolderPlusIcon /> : <MessageSquareIcon />}
            </EmptyMedia>
            {/* With no projects, the button says it all. */}
            {!noProjects && <EmptyTitle>{t("sidebar.empty.sessions")}</EmptyTitle>}
          </EmptyHeader>
          {noProjects && (
            <EmptyContent>
              <Button variant="outline" size="sm" onClick={() => void addProject()}>
                <FolderPlusIcon />
                {t("sidebar.addProject")}
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <SessionList
          counts={counts}
          active={active}
          done={done}
          tasks={tasks}
          hasMore={hasMore}
          loadMore={loadMore}
        />
      )}
      <Profile />
    </div>
  );
}
