import { BellIcon, PanelLeftIcon, PanelRightIcon, SettingsIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@kira/ui/components/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import logo from "../../../../public/kira.png";
import { useText } from "../features/preferences/store";
import { useLayout } from "./store";

/** An icon button that names itself in a tooltip on hover and focus. */
function IconButton({
  label,
  pressed,
  onClick,
  children,
}: {
  label: string;
  pressed?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={label}
            aria-pressed={pressed}
            onClick={onClick}
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  );
}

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
        <IconButton
          label={t("menuBar.toggleSidebar")}
          pressed={sidebarOpen}
          onClick={toggleSidebar}
        >
          <PanelLeftIcon />
        </IconButton>
        {/* The logo is white: it is inverted in the light theme. */}
        <img src={logo} alt="" className="size-5 invert dark:invert-0" />
        <span className="font-heading text-sm font-semibold">Kira</span>
      </div>
      <h1 className="truncate text-sm font-medium">{title}</h1>
      <div className="flex items-center justify-end gap-1">
        {/* No action yet: the notifications list comes later. */}
        <IconButton label={t("menuBar.notifications")} onClick={() => undefined}>
          <BellIcon />
        </IconButton>
        <IconButton label={t("menuBar.settings")} onClick={() => setSettingsOpen(true)}>
          <SettingsIcon />
        </IconButton>
        <IconButton label={t("menuBar.togglePanel")} pressed={panelOpen} onClick={togglePanel}>
          <PanelRightIcon />
        </IconButton>
      </div>
    </header>
  );
}
