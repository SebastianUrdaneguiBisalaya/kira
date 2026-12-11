import { Suspense, lazy, useState } from "react";

import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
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

/** The files that differ from the last commit, with their lines; one can be opened to see its diff. */
export function ChangesSection() {
  const t = useText();
  const session = useLive((state) => state.session);
  const changes = useLive((state) => state.changes);
  const truncated = useLive((state) => state.truncated);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  if (!session) {
    return null;
  }
  const selected = changes.find((change) => change.path === selectedPath) ?? null;
  return (
    <PanelSection title={t("panel.changes")}>
      {changes.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("panel.changes.none")}</p>
      ) : (
        <ul className="flex flex-col">
          {changes.map((change) => (
            <li key={change.path}>
              <Button
                variant="ghost"
                size="sm"
                aria-pressed={selected?.path === change.path}
                className="h-auto w-full justify-start gap-2 px-1.5 py-1 text-xs font-normal aria-pressed:bg-muted"
                onClick={() => setSelectedPath(selected?.path === change.path ? null : change.path)}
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
      )}
      {truncated && <p className="text-xs text-warning">{t("panel.changes.truncated")}</p>}
      {selected && (
        <Suspense
          fallback={<p className="text-xs text-muted-foreground">{t("panel.diff.loading")}</p>}
        >
          <DiffView dir={session.workingDir} change={selected} />
        </Suspense>
      )}
    </PanelSection>
  );
}
