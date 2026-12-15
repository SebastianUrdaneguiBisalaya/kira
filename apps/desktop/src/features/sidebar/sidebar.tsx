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
import { Profile } from "./profile";
import { SessionList } from "./session-list";
import { SkeletonRows } from "./skeleton-rows";
import { useSidebar } from "./store";
import { Toolbar } from "./toolbar";
import { useSidebarData } from "./use-sidebar-data";

/** The left sidebar: where to start, how to narrow, and every session by project. */
export function Sidebar() {
  const t = useText();
  const addProject = useAddProject();
  const setPaletteOpen = usePalette((state) => state.setOpen);
  const filtered = useSidebar((state) => state.states.length > 0);
  const { projects, allProjects, availableProjects, counts, items, loaded, hasMore, loadMore } =
    useSidebarData();

  let empty: string | null = null;
  if (allProjects.length === 0) {
    empty = t("sidebar.empty.projects");
  } else if (filtered && items.length === 0) {
    // Without a filter the projects are listed even with no sessions: their menu is there.
    empty = t("sidebar.empty.results");
  }

  return (
    <div className="flex h-full flex-col gap-2 p-2 text-xs">
      <Toolbar projects={availableProjects} />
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
      {!loaded ? (
        <SkeletonRows count={6} />
      ) : empty ? (
        <Empty className="p-2">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              {allProjects.length === 0 ? <FolderPlusIcon /> : <MessageSquareIcon />}
            </EmptyMedia>
            <EmptyTitle>{empty}</EmptyTitle>
          </EmptyHeader>
          {allProjects.length === 0 && (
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
          projects={projects}
          items={items}
          counts={counts}
          hasMore={hasMore}
          loadMore={loadMore}
        />
      )}
      <Profile />
    </div>
  );
}
