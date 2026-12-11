import { PanelLeftIcon, PanelRightIcon, SettingsIcon } from "lucide-react";

import { Button } from "@kira/ui/components/button";

import logo from "../../../../public/kira.png";
import { useText } from "../features/preferences/store";
import { useLayout } from "./store";

/** The bar shared by every page after onboarding. Only the title changes. */
export function MenuBar({ title }: { title: string }) {
  const t = useText();
  const sidebarOpen = useLayout((state) => state.sidebarOpen);
  const panelOpen = useLayout((state) => state.panelOpen);
  const toggleSidebar = useLayout((state) => state.toggleSidebar);
  const togglePanel = useLayout((state) => state.togglePanel);
  const setSettingsOpen = useLayout((state) => state.setSettingsOpen);

  return (
    <header className="grid h-10 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-2 border-b px-2">
      <div className="flex items-center gap-1">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t("menuBar.toggleSidebar")}
          aria-pressed={sidebarOpen}
          onClick={toggleSidebar}
        >
          <PanelLeftIcon />
        </Button>
        {/* The logo is white: it is inverted in the light theme. */}
        <img src={logo} alt="" className="size-5 invert dark:invert-0" />
        <span className="font-heading text-sm font-semibold">Kira</span>
      </div>
      <h1 className="truncate text-sm font-medium">{title}</h1>
      <div className="flex items-center justify-end gap-1">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t("menuBar.settings")}
          onClick={() => setSettingsOpen(true)}
        >
          <SettingsIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t("menuBar.togglePanel")}
          aria-pressed={panelOpen}
          onClick={togglePanel}
        >
          <PanelRightIcon />
        </Button>
      </div>
    </header>
  );
}
