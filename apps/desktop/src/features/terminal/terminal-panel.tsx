import { PlusIcon, XIcon } from "lucide-react";
import { Suspense, lazy, useCallback, useEffect } from "react";

import { IconButton } from "#components/icon-button";
import { sessions } from "@kira/ipc";
import { Tabs, TabsList, TabsTrigger } from "@kira/ui/components/tabs";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { useTerminals } from "./store";
import type { Tab } from "./store";

// The terminal code is a chunk of its own, read when the first terminal opens.
const TerminalView = lazy(() =>
  import("./terminal-view").then((module) => ({ default: module.TerminalView })),
);

/** One terminal of the panel: shown when it is the active tab of the open session. */
function Slot({
  session,
  tab,
  dir,
  visible,
}: {
  session: string;
  tab: Tab;
  dir: string;
  visible: boolean;
}) {
  const retitle = useTerminals((state) => state.retitle);
  const onTitle = useCallback(
    (title: string) => retitle(session, tab.key, title),
    [retitle, session, tab.key],
  );
  // A command here can switch branch, which the sidebar, header and status bar show.
  const onQuiet = useCallback(() => {
    sessions.refreshBranch(dir).catch((error: unknown) => console.error(error));
  }, [dir]);
  // A shell that ends takes its tab with it, and the panel when it was the last one.
  const onExit = useCallback(() => {
    const { closeTab, groups, setOpen } = useTerminals.getState();
    closeTab(session, tab.key);
    // Another session's terminal ending must not close the panel of the one on screen.
    if (groups[session]?.tabs.length === 1 && useLive.getState().session?.id === session) {
      setOpen(false);
    }
  }, [session, tab.key]);
  return (
    <div className="absolute inset-0 data-[visible=false]:hidden" data-visible={visible}>
      <Suspense fallback={null}>
        <TerminalView
          dir={dir}
          visible={visible}
          onTitle={onTitle}
          onQuiet={onQuiet}
          onExit={onExit}
        />
      </Suspense>
    </div>
  );
}

/**
 * The bottom panel: the tabs of the open session's terminals, and every terminal of every session
 * underneath, hidden when it is not the one shown. Terminals are not unmounted by switching
 * session or closing the panel, which would end them.
 */
export function TerminalPanel() {
  const t = useText();
  const session = useLive((state) => state.session);
  const open = useTerminals((state) => state.open);
  const groups = useTerminals((state) => state.groups);
  const addTab = useTerminals((state) => state.addTab);
  const closeTab = useTerminals((state) => state.closeTab);
  const select = useTerminals((state) => state.select);
  const setOpen = useTerminals((state) => state.setOpen);
  const sessionId = session?.id ?? null;
  const projectId = session?.projectId ?? null;
  const workingDir = session?.workingDir ?? null;
  const group = sessionId ? groups[sessionId] : undefined;
  const hasTabs = (group?.tabs.length ?? 0) > 0;

  // Opening the panel on a session that has no terminal starts one.
  useEffect(() => {
    if (open && sessionId && projectId && workingDir && !hasTabs) {
      addTab(sessionId, projectId, workingDir);
    }
  }, [open, sessionId, projectId, workingDir, hasTabs, addTab]);

  const add = useCallback(() => {
    if (sessionId && projectId && workingDir) {
      addTab(sessionId, projectId, workingDir);
    }
  }, [sessionId, projectId, workingDir, addTab]);
  const close = useCallback(() => {
    if (sessionId && group) {
      closeTab(sessionId, group.active);
      // Closing the last one closes the panel, instead of opening another at once.
      if (group.tabs.length === 1) {
        setOpen(false);
      }
    }
  }, [sessionId, group, closeTab, setOpen]);
  const choose = useCallback(
    (key: unknown) => {
      if (sessionId && typeof key === "string") {
        select(sessionId, key);
      }
    },
    [sessionId, select],
  );

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <div className="flex h-9 shrink-0 items-center gap-1 border-b px-2">
        {group && hasTabs && (
          <Tabs value={group.active} onValueChange={choose} className="min-w-0">
            <TabsList className="max-w-full overflow-x-auto overflow-y-hidden">
              {group.tabs.map((tab) => (
                <TabsTrigger key={tab.key} value={tab.key} className="max-w-40">
                  <span className="truncate">
                    {tab.title ?? t("terminal.default", { number: tab.number })}
                  </span>
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
        )}
        <IconButton label={t("terminal.new")} onClick={add}>
          <PlusIcon />
        </IconButton>
        <IconButton label={t("terminal.close")} disabled={!hasTabs} onClick={close}>
          <XIcon />
        </IconButton>
      </div>
      <div className="relative min-h-0 flex-1">
        {Object.entries(groups).flatMap(([id, owned]) =>
          owned.tabs.map((tab) => (
            <Slot
              key={tab.key}
              session={id}
              tab={tab}
              dir={owned.dir}
              visible={open && id === sessionId && tab.key === owned.active}
            />
          )),
        )}
      </div>
    </div>
  );
}
