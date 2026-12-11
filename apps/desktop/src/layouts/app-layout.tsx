import { useHotkeyAction } from "@usehotkeys/react";
import type { ReactNode } from "react";

import { useText } from "../features/preferences/store";
import { useSessions } from "../features/sessions/store";
import { MenuBar } from "./menu-bar";
import { SettingsDialog } from "./settings-dialog";
import { StatusBar } from "./status-bar";
import { useLayout } from "./store";

/** What every page after onboarding sits in: the menu bar, the sidebar, the page and the panel. */
export function AppLayout({
  title,
  sidebar,
  panel,
  children,
}: {
  title: string;
  /** Content of the left sidebar. */
  sidebar?: ReactNode;
  /** Content of the floating panel. */
  panel?: ReactNode;
  children: ReactNode;
}) {
  const t = useText();
  const startNew = useSessions((state) => state.startNew);
  useHotkeyAction("newSession", startNew, { label: t("sidebar.newSession") });
  const sidebarOpen = useLayout((state) => state.sidebarOpen);
  const panelOpen = useLayout((state) => state.panelOpen);

  return (
    <div className="flex h-screen flex-col">
      <MenuBar title={title} />
      <div className="flex min-h-0 flex-1">
        {sidebarOpen && (
          <aside className="w-64 shrink-0 [scrollbar-gutter:stable] overflow-auto border-r">
            {sidebar}
          </aside>
        )}
        <main className="min-w-0 flex-1 [scrollbar-gutter:stable] overflow-auto">{children}</main>
        {panelOpen && (
          <aside className="w-80 shrink-0 [scrollbar-gutter:stable] overflow-auto border-l">
            {panel}
          </aside>
        )}
      </div>
      <StatusBar />
      <SettingsDialog />
    </div>
  );
}
