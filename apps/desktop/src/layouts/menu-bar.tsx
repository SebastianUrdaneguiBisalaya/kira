import { useHotkeyAction } from "@usehotkeys/react";
import {
  ChartColumnIcon,
  CircleQuestionMarkIcon,
  PanelBottomIcon,
  PanelLeftIcon,
  PanelRightIcon,
  SettingsIcon,
} from "lucide-react";
import { useCallback, useState } from "react";
import type { ReactNode } from "react";

import { IconButton } from "#components/icon-button";

import logo from "../../../../public/kira.png";
import { useText } from "../features/preferences/store";
import { useLive } from "../features/sessions/live";
import { ShortcutsDialog } from "../features/shortcuts/shortcuts-dialog";
import { useOnStatistics, useOpenStatistics } from "../features/statistics/navigation";
import { useTerminals } from "../features/terminal/store";
import { useToggleTerminal } from "../features/terminal/use-toggle-terminal";
import { useLayout } from "./store";

/** The bar shared by every page after onboarding. Only the title changes. */
export function MenuBar({ title }: { title: ReactNode }) {
  const t = useText();
  const sidebarOpen = useLayout((state) => state.sidebarOpen);
  const panelOpen = useLayout((state) => state.panelOpen);
  const toggleSidebar = useLayout((state) => state.toggleSidebar);
  const togglePanel = useLayout((state) => state.togglePanel);
  // The panel exists only with an open session, so there is nothing to toggle without one.
  const hasSession = useLive((state) => state.session !== null);
  const onTogglePanel = useCallback(() => {
    if (hasSession) {
      togglePanel();
    }
  }, [hasSession, togglePanel]);
  const setSettingsOpen = useLayout((state) => state.setSettingsOpen);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const onShowShortcuts = useCallback(() => setShortcutsOpen(true), []);
  const onStatistics = useOnStatistics();
  const openStatistics = useOpenStatistics();
  const terminalOpen = useTerminals((state) => state.open);
  const onToggleTerminal = useToggleTerminal();

  useHotkeyAction("toggleSidebar", toggleSidebar, { label: t("menuBar.toggleSidebar") });
  useHotkeyAction("togglePanel", onTogglePanel, { label: t("menuBar.togglePanel") });
  useHotkeyAction("toggleTerminal", onToggleTerminal, { label: t("menuBar.toggleTerminal") });
  useHotkeyAction("openSettings", () => setSettingsOpen(true), { label: t("menuBar.settings") });

  return (
    <header className="grid h-10 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-2 border-b px-2">
      <div className="flex items-center gap-1">
        <IconButton
          label={t("menuBar.toggleSidebar")}
          action="toggleSidebar"
          pressed={sidebarOpen}
          onClick={toggleSidebar}
        >
          <PanelLeftIcon />
        </IconButton>
        {/* The logo is white: it is inverted in the light theme. */}
        <img src={logo} alt="" className="size-5 invert dark:invert-0" />
        <span className="font-heading text-sm font-semibold">Kira</span>
      </div>
      <h1 className="flex min-w-0 justify-center truncate text-sm font-medium">{title}</h1>
      <div className="flex items-center justify-end gap-1">
        <IconButton label={t("statistics.title")} pressed={onStatistics} onClick={openStatistics}>
          <ChartColumnIcon />
        </IconButton>
        <IconButton
          label={t("menuBar.settings")}
          action="openSettings"
          onClick={() => setSettingsOpen(true)}
        >
          <SettingsIcon />
        </IconButton>
        <IconButton
          label={t("menuBar.toggleTerminal")}
          action="toggleTerminal"
          pressed={hasSession && terminalOpen}
          disabled={!hasSession}
          onClick={onToggleTerminal}
        >
          <PanelBottomIcon />
        </IconButton>
        <IconButton
          label={t("menuBar.togglePanel")}
          action="togglePanel"
          pressed={hasSession && panelOpen}
          disabled={!hasSession}
          onClick={onTogglePanel}
        >
          <PanelRightIcon />
        </IconButton>
        <IconButton label={t("shortcuts.open")} onClick={onShowShortcuts}>
          <CircleQuestionMarkIcon />
        </IconButton>
        <ShortcutsDialog open={shortcutsOpen} onOpenChange={setShortcutsOpen} />
      </div>
    </header>
  );
}
