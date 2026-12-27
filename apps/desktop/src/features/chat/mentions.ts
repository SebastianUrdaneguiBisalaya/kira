/** The agents a message names as `@codex`, read from its plain text: the only form that is stored and sent. */
import type { ProviderId } from "@kira/ipc";

export interface Mention {
  agent: ProviderId;
  /** Where it starts, at its `@`, and where it ends. */
  start: number;
  end: number;
}

/** `@` and a name after a space, unless the word goes on as a path does, such as `@codex/notes.md`. */
const NAME = /(^|\s)@([a-z][\w-]*)(?![\w/@-]|\.\w)/g;

/** Finds the mentions of these agents, in order. */
export function findMentions(text: string, agents: ReadonlySet<ProviderId>): Mention[] {
  if (agents.size === 0 || !text.includes("@")) {
    return [];
  }
  return [...text.matchAll(NAME)].flatMap((match) => {
    const agent = match[2] ?? "";
    const start = match.index + (match[1] ?? "").length;
    return agents.has(agent) ? [{ agent, start, end: start + 1 + agent.length }] : [];
  });
}

/** What a text says besides naming agents. */
export const withoutMentions = (text: string, mentions: Mention[]) =>
  [...mentions, { start: text.length }]
    .map(({ start }, index) => text.slice(mentions[index - 1]?.end ?? 0, start))
    .join("")
    .trim();
