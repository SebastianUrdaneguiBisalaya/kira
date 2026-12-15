import { useVirtualizer } from "@tanstack/react-virtual";
import { useCallback, useRef, useState } from "react";

import { useDebounced } from "#hooks/use-debounced";
import { useLoadNearEnd } from "#hooks/use-load-near-end";
import { usePagedList } from "#hooks/use-paged-list";
import { dialogs, github } from "@kira/ipc";
import type { RemoteRepository } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";
import { Input } from "@kira/ui/components/input";
import { Skeleton } from "@kira/ui/components/skeleton";

import { useText } from "../preferences/store";
import { useStartNew } from "../sessions/navigation";
import { useSessions } from "../sessions/store";
import { useProjectDialog } from "./dialog-store";

const PAGE = 30;

/** Placeholders for repository rows while the first page is read. */
function SkeletonRows() {
  return (
    <div className="flex flex-col" aria-hidden="true">
      {Array.from({ length: 5 }, (_, index) => (
        <div key={index} className="flex h-14 flex-col justify-center gap-1.5 px-3">
          <Skeleton className="h-3.5 w-2/3" />
          <Skeleton className="h-2.5 w-1/2" />
        </div>
      ))}
    </div>
  );
}

function CloneBody() {
  const t = useText();
  const close = useProjectDialog((state) => state.close);
  const startNew = useStartNew();
  const [search, setSearch] = useState("");
  const [cloning, setCloning] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const query = useDebounced(search.trim(), 300);
  const scroller = useRef<HTMLDivElement>(null);

  const fetchPage = useCallback(
    (after: string | null) => github.repositories(query, after, PAGE),
    [query],
  );
  const { items, loaded, hasMore, loadMore } = usePagedList(fetchPage);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 56,
    overscan: 6,
  });
  useLoadNearEnd(scroller, hasMore, loadMore);

  const clone = useCallback(
    async (repository: RemoteRepository) => {
      const parent = await dialogs.pickFolder(t("projects.clone.pick"));
      if (typeof parent !== "string") {
        return;
      }
      setCloning(repository.fullName);
      setFailed(null);
      try {
        const project = await github.clone(repository.fullName, parent);
        useSessions.getState().touch();
        close();
        startNew(project.id);
      } catch (error) {
        console.error(error);
        setFailed((error as { message?: string } | null)?.message ?? t("projects.clone.failed"));
        setCloning(null);
      }
    },
    [close, startNew, t],
  );

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("projects.clone.title")}</DialogTitle>
      </DialogHeader>
      <Input
        autoComplete="off"
        aria-label={t("projects.clone.search")}
        placeholder={t("projects.clone.search")}
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      <div
        ref={scroller}
        aria-busy={!loaded}
        className="h-72 [scrollbar-gutter:stable] overflow-auto rounded-md border"
      >
        {!loaded ? (
          <SkeletonRows />
        ) : items.length === 0 ? (
          <p className="p-4 text-sm text-muted-foreground">{t("projects.clone.empty")}</p>
        ) : (
          <ul className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((row) => {
              const repository = items[row.index];
              if (!repository) {
                return null;
              }
              return (
                <li
                  key={repository.fullName}
                  className="absolute inset-x-0 top-0"
                  style={{ height: row.size, transform: `translateY(${row.start}px)` }}
                >
                  <button
                    type="button"
                    disabled={cloning !== null}
                    onClick={() => void clone(repository)}
                    className="flex size-full flex-col justify-center gap-0.5 px-3 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-60"
                  >
                    <span className="flex items-center gap-2">
                      <span className="truncate text-sm">{repository.fullName}</span>
                      {repository.private && (
                        <Badge variant="outline">{t("projects.clone.private")}</Badge>
                      )}
                      {cloning === repository.fullName && (
                        <span className="text-xs text-muted-foreground">
                          {t("projects.clone.cloning")}
                        </span>
                      )}
                    </span>
                    {repository.description && (
                      <span className="truncate text-2xs text-muted-foreground">
                        {repository.description}
                      </span>
                    )}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </>
  );
}

/** Searches the repositories of the account and clones the chosen one into a folder. */
export function CloneDialog() {
  const open = useProjectDialog((state) => state.dialog?.kind === "clone");
  const close = useProjectDialog((state) => state.close);
  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent>{open && <CloneBody />}</DialogContent>
    </Dialog>
  );
}
