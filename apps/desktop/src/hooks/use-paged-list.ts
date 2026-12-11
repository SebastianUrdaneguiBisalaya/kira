import { useCallback, useEffect, useRef, useState } from "react";

import type { Page } from "@kira/ipc";

/**
 * A list read page by page from an endpoint that returns a `Page`.
 *
 * `loaded` is true once the first page of the current `fetchPage` has arrived; `items` may still
 * hold the previous filter's results until then.
 *
 * `fetchPage` must be stable (wrap it in `useCallback` with the filters it uses): when it
 * changes, the list starts again from the first page. Answers to an old `fetchPage` are dropped.
 */
export function usePagedList<T, Cursor>(
  fetchPage: (after: Cursor | null) => Promise<Page<T, Cursor>>,
) {
  const [items, setItems] = useState<T[]>([]);
  const [next, setNext] = useState<Cursor | null>(null);
  // The `fetchPage` whose first read arrived; `loaded` is false again when the filters change.
  const [readFor, setReadFor] = useState<typeof fetchPage | null>(null);
  const busy = useRef(false);
  const size = useRef(0);
  // Grows with every start, so only the latest one is shown.
  const latest = useRef(0);

  /** Reads pages from the start until `count` items are held, or there are no more. */
  const start = useCallback(
    (count: number) => {
      const request = ++latest.current;
      const read = async () => {
        const all: T[] = [];
        let after: Cursor | null = null;
        do {
          // Each page needs the cursor of the one before, so they cannot run in parallel.
          // oxlint-disable-next-line no-await-in-loop
          const page: Page<T, Cursor> = await fetchPage(after);
          all.push(...page.items);
          after = page.next;
        } while (after !== null && all.length < count);
        return { all, after };
      };
      read().then(
        ({ all, after }) => {
          if (request === latest.current) {
            size.current = all.length;
            setItems(all);
            setNext(after);
            setReadFor(() => fetchPage);
          }
          return undefined;
        },
        (error: unknown) => console.error(error),
      );
    },
    [fetchPage],
  );

  useEffect(() => {
    start(0);
  }, [start]);

  /** Reads the page after the last one; does nothing while another read is running. */
  const loadMore = useCallback(() => {
    if (next === null || busy.current) {
      return;
    }
    busy.current = true;
    const request = latest.current;
    fetchPage(next)
      .then(
        (page) => {
          if (request === latest.current) {
            size.current += page.items.length;
            setItems((previous) => [...previous, ...page.items]);
            setNext(page.next);
          }
          return undefined;
        },
        (error: unknown) => console.error(error),
      )
      .finally(() => {
        busy.current = false;
      });
  }, [fetchPage, next]);

  /** Reads again what is held, so the list changes in place and the user keeps their place. */
  const reload = useCallback(() => start(size.current), [start]);

  return { items, loaded: readFor === fetchPage, hasMore: next !== null, loadMore, reload };
}
