import { useCallback, useRef, useState } from "react";

import { ShortcutHint } from "#components/shortcut-hint";
import { useDebounced } from "#hooks/use-debounced";
import { useLoadNearEnd } from "#hooks/use-load-near-end";
import { useOnMount } from "#hooks/use-on-mount";
import { usePagedList } from "#hooks/use-paged-list";
import { projects as projectsApi, sessions } from "@kira/ipc";
import type { Project, SessionCursor } from "@kira/ipc";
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

import { useText } from "../preferences/store";
import { useOpenSession } from "../sessions/navigation";
import { SkeletonRows } from "../sidebar/skeleton-rows";
import { StateDot } from "../sidebar/state-dot";
import { useSidebar } from "../sidebar/store";
import { usePalette } from "./store";
import type { Command as PaletteCommand } from "./store";

const PAGE = 20;

/** The palette's content. It exists only while the dialog is open, so nothing is read before. */
function Body() {
  const t = useText();
  const setOpen = usePalette((state) => state.setOpen);
  const commands = usePalette((state) => state.commands);
  const select = useOpenSession();
  const setProject = useSidebar((state) => state.setProject);
  const [query, setQuery] = useState("");
  const [projects, setProjects] = useState<Project[]>([]);
  // Those that can still be opened. `projects` keeps every name, for the sessions of the others.
  const [available, setAvailable] = useState<Project[]>([]);
  const listRef = useRef<HTMLDivElement>(null);
  const searched = useDebounced(query.trim(), 200);

  useOnMount(async () => {
    const [all, found] = await Promise.all([projectsApi.list(), projectsApi.listAvailable()]);
    setProjects(all);
    setAvailable(found);
  });

  const fetchPage = useCallback(
    (after: SessionCursor | null) =>
      sessions.list({ query: searched === "" ? null : searched, after, limit: PAGE }),
    [searched],
  );
  const { items, loaded, hasMore, loadMore } = usePagedList(fetchPage);
  useLoadNearEnd(listRef, hasMore, loadMore);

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
    </>
  );
}

/** Search and quick navigation: sessions, projects, pages and actions in one dialog. */
export function CommandPalette() {
  const t = useText();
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
        <Command>
          <Body />
        </Command>
      )}
    </CommandDialog>
  );
}
