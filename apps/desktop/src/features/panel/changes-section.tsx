import { Suspense, lazy, useCallback, useMemo, useState } from "react";

import type { FileChange, Selection } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { CommitForm } from "./commit-form";
import { PanelSection } from "./section";

/** Heavy, so it is read the first time a file is selected. */
const DiffView = lazy(() => import("./diff-view"));

const letters = {
  added: "A",
  modified: "M",
  deleted: "D",
  renamed: "R",
  untracked: "U",
  conflicted: "!",
} as const;

/** What a commit takes: everything when nothing is left out, else the chosen files. */
function selectionOf(changes: FileChange[], included: FileChange[]): Selection {
  if (included.length === changes.length) {
    return "all";
  }
  // A rename needs both of its paths.
  return {
    files: included.flatMap((change) =>
      change.oldPath ? [change.oldPath, change.path] : [change.path],
    ),
  };
}

/**
 * The files that differ from the last commit, with their lines. One can be opened to see its diff
 * in a dialog, which has the room the panel lacks; the checked ones are what the commit below
 * takes.
 */
export function ChangesSection() {
  const t = useText();
  const session = useLive((state) => state.session);
  const changes = useLive((state) => state.changes);
  const truncated = useLive((state) => state.truncated);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  // Files left out, so a file that appears is included by default.
  const [excluded, setExcluded] = useState<ReadonlySet<string>>(new Set());

  const included = useMemo(
    () => changes.filter((change) => !excluded.has(change.path)),
    [changes, excluded],
  );
  const selection = useMemo(() => selectionOf(changes, included), [changes, included]);
  const toggle = useCallback((path: string, checked: boolean) => {
    setExcluded((current) => {
      const next = new Set(current);
      if (checked) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }, []);
  const toggleAll = useCallback(
    (checked: boolean) => setExcluded(checked ? new Set() : new Set(changes.map((c) => c.path))),
    [changes],
  );

  if (!session) {
    return null;
  }
  const selected = changes.find((change) => change.path === selectedPath) ?? null;
  return (
    <PanelSection title={t("panel.changes")}>
      {changes.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("panel.changes.none")}</p>
      ) : (
        <>
          <label className="flex items-center gap-2 px-1.5 text-xs text-muted-foreground">
            <Checkbox
              checked={included.length === changes.length}
              indeterminate={included.length > 0 && included.length < changes.length}
              onCheckedChange={toggleAll}
            />
            {t("panel.changes.selectAll")}
          </label>
          <ul className="flex flex-col">
            {changes.map((change) => (
              <li key={change.path} className="flex items-center gap-1">
                <Checkbox
                  className="ml-1.5"
                  aria-label={t("panel.changes.include", { path: change.path })}
                  checked={!excluded.has(change.path)}
                  onCheckedChange={(checked) => toggle(change.path, checked)}
                />
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-auto min-w-0 flex-1 justify-start gap-2 px-1.5 py-1 text-xs font-normal"
                  onClick={() => setSelectedPath(change.path)}
                >
                  <span
                    title={t(`panel.kind.${change.kind}`)}
                    className="w-3 shrink-0 text-center font-mono text-muted-foreground"
                  >
                    {letters[change.kind]}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-left">{change.path}</span>
                  {change.added !== null && <span className="text-success">+{change.added}</span>}
                  {change.removed !== null && (
                    <span className="text-destructive">−{change.removed}</span>
                  )}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
      {truncated && <p className="text-xs text-warning">{t("panel.changes.truncated")}</p>}
      <Dialog open={selected !== null} onOpenChange={(open) => !open && setSelectedPath(null)}>
        <DialogContent className="flex h-[min(52rem,90vh)] flex-col gap-3 sm:max-w-6xl">
          <DialogHeader>
            <DialogTitle className="truncate font-mono text-sm">{selected?.path}</DialogTitle>
          </DialogHeader>
          <div className="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-auto">
            {selected && (
              <Suspense
                fallback={
                  <p className="text-xs text-muted-foreground">{t("panel.diff.loading")}</p>
                }
              >
                <DiffView dir={session.workingDir} change={selected} />
              </Suspense>
            )}
          </div>
        </DialogContent>
      </Dialog>
      {changes.length > 0 && (
        <CommitForm dir={session.workingDir} selection={selection} count={included.length} />
      )}
    </PanelSection>
  );
}
