import { Outlet, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useRef } from "react";

import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@kira/ui/components/resizable";

import { RightPanel } from "../features/panel/panel";
import { useText } from "../features/preferences/store";
import { useSelectedSession } from "../features/sessions/navigation";
import { SessionMenu } from "../features/sessions/session-menu";
import { useSession } from "../features/sessions/use-session";
import { Sidebar } from "../features/sidebar/sidebar";
import { useOnStatistics } from "../features/statistics/navigation";
import { useTerminals } from "../features/terminal/store";
import { TerminalPanel } from "../features/terminal/terminal-panel";
import { AppLayout } from "../layouts/app-layout";

/** The main page, shown once onboarding is done: the sidebar and the chat route inside the layout. */
export function HomePage() {
  const t = useText();
  const session = useSession(useSelectedSession());
  const onGitHub = useParams({ strict: false, select: (params) => params.projectId !== undefined });
  const onStatistics = useOnStatistics();
  const open = useTerminals((state) => state.open);
  const setOpen = useTerminals((state) => state.setOpen);
  const hasSession = session !== null;
  const visible = open && hasSession;
  const terminal = useRef<{ collapse: () => void; expand: () => void } | null>(null);
  const bind = useCallback((handle: { collapse: () => void; expand: () => void } | null) => {
    terminal.current = handle;
  }, []);
  // The panel is collapsed, not removed, so the terminals in it keep running.
  useEffect(() => {
    if (visible) {
      terminal.current?.expand();
    } else {
      terminal.current?.collapse();
    }
  }, [visible]);
  const resized = useCallback(
    (size: { asPercentage: number }) => {
      // Dragging the panel shut closes it; no session only hides it for now.
      if (hasSession) {
        setOpen(size.asPercentage > 0);
      }
    },
    [hasSession, setOpen],
  );

  return (
    <AppLayout
      title={
        session ? (
          <SessionMenu session={session} />
        ) : onGitHub ? (
          t("github.title")
        ) : onStatistics ? (
          t("statistics.title")
        ) : (
          t("home.title")
        )
      }
      sidebar={<Sidebar />}
      panel={session ? <RightPanel /> : undefined}
    >
      <ResizablePanelGroup orientation="vertical">
        <ResizablePanel minSize="25%">
          <div className="h-full">
            <Outlet />
          </div>
        </ResizablePanel>
        <ResizableHandle className={visible ? undefined : "hidden"} />
        <ResizablePanel
          collapsible
          collapsedSize="0%"
          defaultSize="0%"
          minSize="15%"
          panelRef={bind}
          onResize={resized}
        >
          <TerminalPanel />
        </ResizablePanel>
      </ResizablePanelGroup>
    </AppLayout>
  );
}
