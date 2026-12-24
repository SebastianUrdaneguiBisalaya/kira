/**
 * Ties what a reviewer found to the lines of the diff. Loaded when a review ends, since it needs the
 * library of the diff.
 */
import { isDelete, isNormal, parseDiff } from "react-diff-view";

import { git } from "@kira/ipc";
import type { FileChange, Finding } from "@kira/ipc";

import { linesOf, rangeOf } from "./code-range";
import type { CodeRange, DiffLine } from "./code-range";

/** A finding on lines the diff has. */
export interface LocatedFinding {
  path: string;
  range: CodeRange;
  comment: string;
}

const numberOf = ({ change }: DiffLine) =>
  isNormal(change) ? change.newLineNumber : change.lineNumber;

async function read(dir: string, change: FileChange): Promise<DiffLine[]> {
  const { text } = await git.diff(dir, change);
  try {
    return linesOf(parseDiff(text)[0]?.hunks ?? []);
  } catch {
    return [];
  }
}

/** The lines a finding names, within one hunk; `null` if the diff does not show them. */
function exact(lines: DiffLine[], { line, endLine, removed }: Finding): CodeRange | null {
  const named = lines.flatMap((item, index) => {
    const number = numberOf(item);
    return isDelete(item.change) === removed && number >= line && number <= endLine ? [index] : [];
  });
  const start = named[0];
  if (start === undefined) {
    return null;
  }
  const hunk = lines[start]?.hunk;
  const together = named.filter((index) => lines[index]?.hunk === hunk);
  const end = together.at(-1) ?? start;
  return rangeOf(lines.slice(start, end + 1));
}

/** The line closest to `line`. */
function nearest(lines: DiffLine[], line: number): CodeRange | null {
  let best = lines[0];
  for (const item of lines) {
    if (best && Math.abs(numberOf(item) - line) < Math.abs(numberOf(best) - line)) {
      best = item;
    }
  }
  return best ? rangeOf([best]) : null;
}

/**
 * Places each finding in the diff. One on lines the diff does not show goes to the closest line, or
 * to another file if its own has no diff, and says which place it is about, so none is lost.
 */
export async function locate(dir: string, findings: Finding[]): Promise<LocatedFinding[]> {
  if (findings.length === 0) {
    return [];
  }
  const { changes } = await git.status(dir);
  const files = new Map<string, DiffLine[]>();
  const linesIn = async (path: string) => {
    const change = changes.find((item) => item.path === path);
    const known = files.get(path) ?? (change ? await read(dir, change) : []);
    files.set(path, known);
    return known;
  };

  const located: LocatedFinding[] = [];
  for (const finding of findings) {
    const path = finding.path.replace(/^\.\//, "");
    // Findings share files, and reading them in order reads each one once.
    // oxlint-disable-next-line no-await-in-loop
    const lines = await linesIn(path);
    const range = exact(lines, finding);
    if (range) {
      located.push({ path, range, comment: finding.comment });
      continue;
    }
    const comment = `\`${path}:${finding.line}\`\n${finding.comment}`;
    for (const target of [path, ...changes.map((change) => change.path)]) {
      // oxlint-disable-next-line no-await-in-loop
      const close = nearest(await linesIn(target), finding.line);
      if (close) {
        located.push({ path: target, range: close, comment });
        break;
      }
    }
  }
  if (located.length < findings.length) {
    throw new Error("the changes are gone");
  }
  return located;
}
