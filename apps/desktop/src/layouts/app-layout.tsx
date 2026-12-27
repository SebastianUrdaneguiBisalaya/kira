import { useRouter } from "@tanstack/react-router";
import { useHotkeyAction } from "@usehotkeys/react";
import {
  ChartColumnIcon,
  FolderPlusIcon,
  PanelLeftIcon,
  PanelRightIcon,
  PlusIcon,
  SettingsIcon,
} from "lucide-react";
import type { ReactNode } from "react";
import { useMemo } from "react";

import { useOnMount } from "#hooks/use-on-mount";

import { AppToaster } from "../features/notifications/app-toaster";
import { useGithubWatch } from "../features/notifications/use-github-watch";
import { CommandPalette } from "../features/palette/command-palette";
import { usePalette } from "../features/palette/store";
import { usePaletteCommands } from "../features/palette/use-palette-commands";
import { useText } from "../features/preferences/store";
import { useAddProject } from "../features/projects/add-project";
import { ProjectDialogs } from "../features/projects/project-dialogs";
import { useProjectsSync } from "../features/projects/use-projects-sync";
import { DeleteDialog } from "../features/sessions/delete-dialog";
import { useLive } from "../features/sessions/live";
import { useStartNewHere } from "../features/sessions/navigation";
import { RenameDialog } from "../features/sessions/rename-dialog";
import { useLiveSession } from "../features/sessions/use-live-session";
import { useOverlaps } from "../features/sessions/use-overlaps";
import { useSessionCommands } from "../features/sessions/use-session-commands";
import { SettingsDialog } from "../features/settings/settings-dialog";
import { useOpenStatistics } from "../features/statistics/navigation";
import { useUpdates } from "../features/updates/store";
import { UpdateDialog } from "../features/updates/update-dialog";
import { MenuBar } from "./menu-bar";
import { StatusBar } from "./status-bar";
import { useLayout } from "./store";

/** What every page after onboarding sits in: the menu bar, the sidebar, the page and the panel. */
export function AppLayout({
  title,
  sidebar,
  panel,
  children,
}: {
  /** The header's centre: plain text or a control. */
  title: ReactNode;
  /** Content of the left sidebar. */
  sidebar?: ReactNode;
  /** Content of the floating panel; without it the page takes the whole width. */
  panel?: ReactNode;
  children: ReactNode;
}) {
  const t = useText();
  const startNew = useStartNewHere();
  const addProject = useAddProject();
  const openStatistics = useOpenStatistics();
  const history = useRouter().history;
  useHotkeyAction("goBack", () => history.back(), { label: t("keymap.goBack") });
  useHotkeyAction("goForward", () => history.forward(), { label: t("keymap.goForward") });
  const sidebarOpen = useLayout((state) => state.sidebarOpen);
  const panelOpen = useLayout((state) => state.panelOpen);
  const toggleSidebar = useLayout((state) => state.toggleSidebar);
  const togglePanel = useLayout((state) => state.togglePanel);
  const hasSession = useLive((state) => state.session !== null);
  const setSettingsOpen = useLayout((state) => state.setSettingsOpen);
  const setPaletteOpen = usePalette((state) => state.setOpen);
  const checkForUpdate = useUpdates((state) => state.check);

  // Once per launch: the store ignores the announcement after the first.
  useOnMount(() => checkForUpdate(true));

  useHotkeyAction("newSession", startNew, { label: t("sidebar.newSession") });
  useHotkeyAction("openPalette", () => setPaletteOpen(true), { label: t("sidebar.search") });
  const commands = useMemo(
    () => [
      {
        id: "new-session",
        group: "actions" as const,
        label: t("sidebar.newSession"),
        icon: PlusIcon,
        action: "newSession" as const,
        run: startNew,
      },
      {
        id: "add-project",
        group: "actions" as const,
        label: t("sidebar.addProject"),
        icon: FolderPlusIcon,
        run: () => void addProject(),
      },
      {
        id: "statistics",
        group: "actions" as const,
        label: t("statistics.title"),
        icon: ChartColumnIcon,
        run: openStatistics,
      },
      {
        id: "settings",
        group: "actions" as const,
        label: t("menuBar.settings"),
        icon: SettingsIcon,
        action: "openSettings" as const,
        run: () => setSettingsOpen(true),
      },
      {
        id: "toggle-sidebar",
        group: "actions" as const,
        label: t("menuBar.toggleSidebar"),
        icon: PanelLeftIcon,
        action: "toggleSidebar" as const,
        run: toggleSidebar,
      },
      // The panel exists only with an open session.
      ...(hasSession
        ? [
            {
              id: "toggle-panel",
              group: "actions" as const,
              label: t("menuBar.togglePanel"),
              icon: PanelRightIcon,
              action: "togglePanel" as const,
              run: togglePanel,
            },
          ]
        : []),
    ],
    [
      t,
      startNew,
      addProject,
      openStatistics,
      setSettingsOpen,
      toggleSidebar,
      togglePanel,
      hasSession,
    ],
  );
  usePaletteCommands(commands);
  useSessionCommands();
  useLiveSession();
  useOverlaps();
  useProjectsSync();
  useGithubWatch();

  return (
    <div className="flex h-screen flex-col">
      <MenuBar title={title} />
      <div className="flex min-h-0 flex-1">
        {/* Hidden, not removed: the sidebar keeps what it read, so showing it again asks for nothing. */}
        <aside
          className="w-64 shrink-0 overflow-hidden border-r data-[open=false]:hidden"
          data-open={sidebarOpen}
        >
          {sidebar}
        </aside>
        <main className="min-w-0 flex-1 overflow-hidden">{children}</main>
        {/* Floats beside the page, and exists only while there is something to show. */}
        {panel && (
          <aside
            className="my-2 mr-2 w-80 shrink-0 [scrollbar-gutter:stable] overflow-auto rounded-xl bg-card ring-1 ring-foreground/10 data-[open=false]:hidden"
            data-open={panelOpen}
          >
            {panel}
          </aside>
        )}
      </div>
      <StatusBar />
      <SettingsDialog />
      <UpdateDialog />
      <RenameDialog />
      <DeleteDialog />
      <ProjectDialogs />
      <CommandPalette />
      <AppToaster />
    </div>
  );
}
