import { useEffect, useState } from "react";

import { useDebounced } from "#hooks/use-debounced";
import { sessions } from "@kira/ipc";
import type { ProviderId, SlashCommand } from "@kira/ipc";

/** Most files offered at once. */
const FILES = 8;

/** One thing the user can pick while typing `@` or `/`. */
export interface Suggestion {
  kind: "file" | "command";
  /** What replaces the typed word. */
  value: string;
  /** Short help, such as what a command does. */
  hint: string;
}

/** The word being typed at the caret, if it starts with `@` or `/`. */
export interface Token {
  kind: "file" | "command";
  /** Where the word starts, including its `@` or `/`. */
  start: number;
  query: string;
}

/** Finds the `@file` or `/command` the caret is in. A command only counts at the very start. */
export function tokenAt(text: string, caret: number): Token | null {
  const before = text.slice(0, caret);
  const file = /(^|\s)@([^\s@]*)$/.exec(before);
  if (file) {
    const query = file[2] ?? "";
    return { kind: "file", start: caret - query.length - 1, query };
  }
  const command = /^\/([^\s/]*)$/.exec(before);
  if (command) {
    return { kind: "command", start: 0, query: command[1] ?? "" };
  }
  return null;
}

/** Files of the working folder and the provider's commands that match the word at the caret. */
export function useSuggestions(
  token: Token | null,
  dir: string | null,
  provider: ProviderId | null,
  commandsSupported: boolean,
): Suggestion[] {
  const query = useDebounced(token?.kind === "file" ? token.query : null, 120);
  const [files, setFiles] = useState<{ key: string; paths: string[] }>({ key: "", paths: [] });
  const [commands, setCommands] = useState<{ key: string; list: SlashCommand[] }>({
    key: "",
    list: [],
  });
  const filesKey = `${dir ?? ""}\n${query ?? ""}`;
  const commandsKey = `${provider ?? ""}\n${dir ?? ""}`;

  useEffect(() => {
    if (!dir || query === null) {
      return undefined;
    }
    let cancelled = false;
    sessions.searchFiles(dir, query, FILES).then(
      (paths) => {
        if (!cancelled) {
          setFiles({ key: filesKey, paths });
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      cancelled = true;
    };
  }, [dir, query, filesKey]);

  const wantsCommands = token?.kind === "command" && commandsSupported;
  useEffect(() => {
    if (!wantsCommands || !provider || !dir) {
      return undefined;
    }
    let cancelled = false;
    sessions.slashCommands(provider, dir).then(
      (list) => {
        if (!cancelled) {
          setCommands({ key: commandsKey, list });
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      cancelled = true;
    };
  }, [wantsCommands, provider, dir, commandsKey]);

  if (token?.kind === "file") {
    // Results of an older word are not shown for the new one.
    const fresh = files.key === filesKey ? files.paths : [];
    return fresh.map((path) => ({ kind: "file", value: path, hint: "" }));
  }
  if (token?.kind === "command" && commandsSupported && commands.key === commandsKey) {
    const needle = token.query.toLowerCase();
    const matching = commands.list.filter((command) => command.name.toLowerCase().includes(needle));
    // Commands that start with what was typed come first.
    const starting = matching.filter((command) => command.name.toLowerCase().startsWith(needle));
    const others = matching.filter((command) => !command.name.toLowerCase().startsWith(needle));
    return [...starting, ...others]
      .slice(0, FILES)
      .map((command) => ({ kind: "command", value: command.name, hint: command.description }));
  }
  return [];
}
