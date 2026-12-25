import { TriangleAlertIcon } from "lucide-react";

import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { useOpenSession } from "../sessions/navigation";

/** Files named for each session; the rest are counted. */
const NAMED = 3;

/** The other sessions that changed the same files in another folder, each with a way to open it. */
export function Overlaps() {
  const t = useText();
  const open = useOpenSession();
  const overlaps = useLive((state) => state.overlaps);
  if (overlaps.length === 0) {
    return null;
  }
  return (
    <ul className="flex flex-col gap-2">
      {overlaps.map(({ session, title, files }) => (
        <li key={session} className="flex gap-2 rounded-md border p-2 text-xs">
          <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0 text-warning" />
          <div className="flex min-w-0 flex-1 flex-col items-start gap-1">
            <p className="break-words">{t("panel.overlap", { title })}</p>
            <ul className="w-full text-muted-foreground">
              {files.slice(0, NAMED).map((file) => (
                <li key={file} title={file} className="truncate">
                  {file}
                </li>
              ))}
              {files.length > NAMED && (
                <li>{t("panel.overlap.more", { count: files.length - NAMED })}</li>
              )}
            </ul>
            <Button variant="outline" size="xs" onClick={() => open(session)}>
              {t("notifications.openSession")}
            </Button>
          </div>
        </li>
      ))}
    </ul>
  );
}
