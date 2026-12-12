import { useCallback, useMemo } from "react";

import { usePagedList } from "#hooks/use-paged-list";
import { github } from "@kira/ipc";
import type { Filter, GitHubTarget, Issue, Page, PullRequest } from "@kira/ipc";

/** Which list the page shows. */
export type Kind = "issues" | "pulls" | "runs";

/** A row of either list; pull requests have everything an issue has. */
export type Entry = Issue | PullRequest;

const PAGE = 30;

/** The issues or pull requests of the project at `dir`, read page by page as the user scrolls. */
export function useGithubList(dir: string, kind: "issues" | "pulls", filter: Filter) {
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const fetchPage = useCallback(
    (after: number | null): Promise<Page<Entry, number>> =>
      kind === "issues"
        ? github.issues(target, filter, after, PAGE)
        : github.pullRequests(target, filter, after, PAGE),
    [target, kind, filter],
  );
  return usePagedList(fetchPage);
}
