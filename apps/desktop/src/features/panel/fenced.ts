/** A Markdown code block, whose fence is longer than any in the code so the code cannot close it. */
export function fenced(code: string, language = "") {
  const longest = Math.max(2, ...(code.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}${language}\n${code.trimEnd()}\n${fence}`;
}
