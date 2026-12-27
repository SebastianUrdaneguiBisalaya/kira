import { ArrowDownIcon, ArrowUpIcon, CornerDownLeftIcon } from "lucide-react";
import { useCallback, useRef, useState } from "react";

import { ShortcutHint } from "#components/shortcut-hint";
import { StateDot } from "#components/state-dot";
import { useDebounced } from "#hooks/use-debounced";
import { useIgnoreStillPointer } from "#hooks/use-ignore-still-pointer";
import { useLoadNearEnd } from "#hooks/use-load-near-end";
import { usePagedList } from "#hooks/use-paged-list";
import { sessions } from "@kira/ipc";
import type { MessageMatch, Page, SessionCursor } from "@kira/ipc";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandShortcut,
} from "@kira/ui/components/command";
import { Kbd } from "@kira/ui/components/kbd";

import { useText } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useOpenSession } from "../sessions/navigation";
import { SkeletonRows } from "../sidebar/skeleton-rows";
import { useSidebar } from "../sidebar/store";
import { usePalette } from "./store";
import type { Command as PaletteCommand } from "./store";

const PAGE = 20;
/** Shorter texts are in almost every conversation. */
const MIN_SEARCH = 2;
const nothing: Page<MessageMatch, number> = { items: [], next: null };

/** The keys that work in the palette, always in sight below the results. */
function Keys() {
  const t = useText();
  return (
    <div className="flex shrink-0 flex-row items-center justify-between gap-4 border-t px-2 pt-2 pb-1 text-xs text-muted-foreground">
      <div className="flex items-center gap-1">
        <Kbd>
          <ArrowUpIcon aria-label={t("palette.keys.up")} />
        </Kbd>
        <Kbd>
          <ArrowDownIcon aria-label={t("palette.keys.down")} />
        </Kbd>
        {t("palette.keys.move")}
      </div>
      <div className="flex items-center gap-3">
        <span className="flex items-center gap-1">
          <Kbd>Esc</Kbd>
          {t("palette.keys.close")}
        </span>
        <span className="flex items-center gap-1">
          <Kbd>
            <CornerDownLeftIcon aria-label="Enter" />
          </Kbd>
          {t("palette.keys.choose")}
        </span>
      </div>
    </div>
  );
}

/** The palette's content. It exists only while the dialog is open, so nothing is read before. */
function Body() {
  const t = useText();
  const setOpen = usePalette((state) => state.setOpen);
  const commands = usePalette((state) => state.commands);
  const select = useOpenSession();
  const setProject = useSidebar((state) => state.setProject);
  const [query, setQuery] = useState("");
  const projects = useProjects((state) => state.all);
  // Those that can still be opened. `projects` keeps every name, for the sessions of the others.
  const available = useProjects((state) => state.available);
  const listRef = useRef<HTMLDivElement>(null);
  const searched = useDebounced(query.trim(), 200);

  const fetchPage = useCallback(
    (after: SessionCursor | null) =>
      sessions.list({ query: searched === "" ? null : searched, after, limit: PAGE }),
    [searched],
  );
  const { items, loaded, hasMore, loadMore } = usePagedList(fetchPage);
  useLoadNearEnd(listRef, hasMore, loadMore);
  const fetchMatches = useCallback(
    (after: number | null) =>
      searched.length < MIN_SEARCH
        ? Promise.resolve(nothing)
        : sessions.searchMessages(searched, after, PAGE),
    [searched],
  );
  const matches = usePagedList(fetchMatches);
  useLoadNearEnd(listRef, matches.hasMore, matches.loadMore);

  const projectNames = new Map(projects.map((project) => [project.id, project.name]));
  const run = (action: () => void) => {
    setOpen(false);
    action();
  };
  const group = (kind: PaletteCommand["group"], heading: string) => {
    const own = commands.filter((command) => command.group === kind);
    return (
      own.length > 0 && (
        <CommandGroup heading={heading}>
          {own.map((command) => (
            <CommandItem key={command.id} value={command.label} onSelect={() => run(command.run)}>
              {command.icon && <command.icon />}
              {command.label}
              {command.action && (
                <CommandShortcut>
                  <ShortcutHint action={command.action} />
                </CommandShortcut>
              )}
            </CommandItem>
          ))}
        </CommandGroup>
      )
    );
  };

  return (
    <>
      <CommandInput value={query} onValueChange={setQuery} placeholder={t("palette.placeholder")} />
      <CommandList ref={listRef}>
        <CommandEmpty>{t("palette.empty")}</CommandEmpty>
        {!loaded && <SkeletonRows count={3} />}
        {loaded && items.length > 0 && (
          <CommandGroup heading={t("palette.sessions")}>
            {items.map((session) => (
              <CommandItem
                key={session.id}
                value={`${session.title} ${session.id}`}
                onSelect={() => run(() => select(session.id))}
              >
                <StateDot state={session.state} />
                <span className="truncate">{session.title}</span>
                <CommandShortcut>{projectNames.get(session.projectId)}</CommandShortcut>
              </CommandItem>
            ))}
          </CommandGroup>
        )}
        {matches.items.length > 0 && (
          <CommandGroup heading={t("palette.messages")}>
            {matches.items.map(({ messageId, sessionId, title, projectId, fragment }) => (
              <CommandItem
                key={messageId}
                value={`message-${messageId}`}
                // The backend already chose them, so the palette's own filter lets them through.
                keywords={[query]}
                onSelect={() => run(() => select(sessionId, messageId))}
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate">{title}</span>
                  <span className="line-clamp-2 text-xs break-words text-muted-foreground">
                    {fragment.before}
                    <mark className="rounded-sm bg-primary/20 text-foreground">
                      {fragment.found}
                    </mark>
                    {fragment.after}
                  </span>
                </span>
                <CommandShortcut>{projectNames.get(projectId)}</CommandShortcut>
              </CommandItem>
            ))}
          </CommandGroup>
        )}
        {available.length > 0 && (
          <CommandGroup heading={t("palette.projects")}>
            {available.map((project) => (
              <CommandItem
                key={project.id}
                value={`${project.name} ${project.id}`}
                onSelect={() => run(() => setProject(project.id))}
              >
                {project.name}
              </CommandItem>
            ))}
          </CommandGroup>
        )}
        {group("pages", t("palette.pages"))}
        {group("actions", t("palette.actions"))}
      </CommandList>
      <Keys />
    </>
  );
}

/** Search and quick navigation: sessions, projects, pages and actions in one dialog. */
export function CommandPalette() {
  const t = useText();
  const ignoreStillPointer = useIgnoreStillPointer();
  const open = usePalette((state) => state.open);
  const setOpen = usePalette((state) => state.setOpen);
  return (
    <CommandDialog
      open={open}
      onOpenChange={setOpen}
      title={t("palette.title")}
      description={t("palette.description")}
    >
      {/* The input and the list need the `Command` context, which the dialog does not give. */}
      {open && (
        <Command onPointerMoveCapture={ignoreStillPointer}>
          <Body />
        </Command>
      )}
    </CommandDialog>
  );
}
