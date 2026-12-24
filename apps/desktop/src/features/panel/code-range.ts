/** Lines of a diff that a comment is about. */
import { getChangeKey, isDelete, isInsert, isNormal } from "react-diff-view";
import type { ChangeData, HunkData } from "react-diff-view";

export interface CodeRange {
  /** Keys of the first and last line in the diff. */
  first: string;
  last: string;
  /** Line numbers: in the old file when every line was removed, otherwise in the new one. */
  from: number;
  to: number;
  removed: boolean;
  /** The lines as the diff shows them, each with its sign. */
  code: string;
}

/** One line of the diff, with the hunk it belongs to. */
export interface DiffLine {
  key: string;
  hunk: number;
  change: ChangeData;
}

/** Every line of the diff, in order. */
export const linesOf = (hunks: HunkData[]): DiffLine[] =>
  hunks.flatMap((hunk, index) =>
    hunk.changes.map((change) => ({ key: getChangeKey(change), hunk: index, change })),
  );

const signed = (change: ChangeData) =>
  `${isInsert(change) ? "+" : isDelete(change) ? "-" : " "}${change.content}`;

const codeOf = (lines: DiffLine[]) => lines.map((line) => signed(line.change)).join("\n");

/** Describes consecutive lines; `null` if there are none. */
export function rangeOf(lines: DiffLine[]): CodeRange | null {
  const first = lines[0];
  const last = lines.at(-1);
  if (!first || !last) {
    return null;
  }
  const kept = lines.filter((line) => !isDelete(line.change));
  const removed = kept.length === 0;
  const numbers = (removed ? lines : kept).map(({ change }) =>
    isNormal(change) ? change.newLineNumber : change.lineNumber,
  );
  return {
    first: first.key,
    last: last.key,
    from: numbers[0] ?? 0,
    to: numbers.at(-1) ?? 0,
    removed,
    code: codeOf(lines),
  };
}

/** Whether the diff still shows the same code in the same place. */
export function isCurrent(range: CodeRange, lines: DiffLine[], indexes: Map<string, number>) {
  const start = indexes.get(range.first);
  const end = indexes.get(range.last);
  return (
    start !== undefined && end !== undefined && codeOf(lines.slice(start, end + 1)) === range.code
  );
}
