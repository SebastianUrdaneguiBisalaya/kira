import { FolderPlusIcon, PlusIcon, SearchIcon } from "lucide-react";

import { useShortcutText } from "#hooks/use-shortcut-text";
import { dialogs, projects as projectsApi } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useText } from "../preferences/store";
import { useSessions } from "../sessions/store";
import { Filters } from "./filters";
import { Profile } from "./profile";
import { SessionList } from "./session-list";
import { useSidebar } from "./store";
import { useSidebarData } from "./use-sidebar-data";

/** The left sidebar: where to start, how to narrow, and every session by project. */
export function Sidebar() {
  const t = useText();
  const newSessionKeys = useShortcutText("newSession");
  const startNew = useSessions((state) => state.startNew);
  const filtered = useSidebar((state) => state.project !== null || state.states.length > 0);
  const { projects, allProjects, counts, items, loaded, hasMore, loadMore, reloadProjects } =
    useSidebarData();

  const addProject = async () => {
    const path = await dialogs.pickFolder(t("sidebar.addProject.pick"));
    if (typeof path !== "string") {
      return;
    }
    try {
      await projectsApi.add(path);
      reloadProjects();
    } catch (error) {
      console.error(error);
    }
  };

  let empty: string | null = null;
  if (allProjects.length === 0) {
    empty = t("sidebar.empty.projects");
  } else if (loaded && items.length === 0) {
    empty = filtered ? t("sidebar.empty.results") : t("sidebar.empty.sessions");
  }

  return (
    <div className="flex h-full flex-col gap-2 p-2">
      <div className="flex items-center gap-1">
        <Button className="flex-1 justify-between" onClick={startNew}>
          <span className="flex items-center gap-1.5">
            <PlusIcon />
            {t("sidebar.newSession")}
          </span>
          {newSessionKeys && <span className="text-xs opacity-70">{newSessionKeys}</span>}
        </Button>
        <Tooltip>
          <TooltipTrigger
            render={
              <Button
                variant="ghost"
                size="icon"
                aria-label={t("sidebar.addProject")}
                onClick={() => void addProject()}
              />
            }
          >
            <FolderPlusIcon />
          </TooltipTrigger>
          <TooltipContent side="bottom">{t("sidebar.addProject")}</TooltipContent>
        </Tooltip>
      </div>
      {/* Opens the command palette once it exists. */}
      <Button variant="outline" className="justify-start text-muted-foreground">
        <SearchIcon />
        {t("sidebar.search")}
      </Button>
      <Filters projects={allProjects} />
      {empty ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 px-4 text-center text-sm text-muted-foreground">
          <p>{empty}</p>
          {allProjects.length === 0 && (
            <Button variant="outline" size="sm" onClick={() => void addProject()}>
              <FolderPlusIcon />
              {t("sidebar.addProject")}
            </Button>
          )}
        </div>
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
