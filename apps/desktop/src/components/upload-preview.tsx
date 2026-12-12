import { useVirtualizer } from "@tanstack/react-virtual";
import { useCallback, useEffect, useRef, useState } from "react";

import { git } from "@kira/ipc";
import type { UploadPreview } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kira/ui/components/dialog";

import { useText } from "../features/preferences/store";

/**
 * The files git would upload, with the button that uploads them. Nothing is uploaded before the
 * user presses it. Shown before the first upload of a project.
 */
export function UploadPreviewBody({
  dir,
  onPublished,
  onCancel,
}: {
  dir: string;
  /** The branch was uploaded. */
  onPublished: () => void | Promise<void>;
  onCancel: () => void;
}) {
  const t = useText();
  const [preview, setPreview] = useState<UploadPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    git.uploadPreview(dir).then(
      (found) => {
        if (current) {
          setPreview(found);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed(t("upload.failed"));
        }
      },
    );
    return () => {
      current = false;
    };
  }, [dir, t]);

  // The virtualizer's functions cannot be memoized; nothing here depends on that.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: preview?.files.length ?? 0,
    getScrollElement: () => scroller.current,
    estimateSize: () => 24,
    overscan: 12,
  });

  const publish = useCallback(async () => {
    setBusy(true);
    setFailed(null);
    try {
      await git.publish(dir);
      await onPublished();
    } catch (error) {
      console.error(error);
      // Git's own words say why: no commits yet, no access, a rejected push.
      setFailed((error as { message?: string } | null)?.message ?? t("upload.failed"));
    } finally {
      setBusy(false);
    }
  }, [dir, onPublished, t]);

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("upload.title")}</DialogTitle>
        <DialogDescription>{t("upload.description")}</DialogDescription>
      </DialogHeader>
      {preview && (
        <p className="text-xs text-muted-foreground">
          {preview.truncated
            ? t("upload.truncated", { count: preview.files.length })
            : t("upload.count", { count: preview.files.length })}
        </p>
      )}
      <div
        ref={scroller}
        className="h-60 [scrollbar-gutter:stable] overflow-auto rounded-md border font-mono text-xs"
      >
        <ul className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((row) => (
            <li
              key={row.index}
              className="absolute inset-x-0 top-0 truncate px-3 leading-6"
              style={{ height: row.size, transform: `translateY(${row.start}px)` }}
            >
              {preview?.files[row.index]}
            </li>
          ))}
        </ul>
        {preview && preview.files.length === 0 && (
          <p className="p-3 font-sans text-sm text-muted-foreground">{t("upload.empty")}</p>
        )}
      </div>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onCancel}>
          {t("session.cancel")}
        </Button>
        <Button type="button" disabled={busy || preview === null} onClick={() => void publish()}>
          {t("upload.publish")}
        </Button>
      </DialogFooter>
    </>
  );
}

/** The preview in a dialog of its own, for a branch that is about to be published. */
export function UploadDialog({
  dir,
  open,
  onClose,
  onPublished,
}: {
  dir: string;
  open: boolean;
  onClose: () => void;
  onPublished: () => void | Promise<void>;
}) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        {open && <UploadPreviewBody dir={dir} onPublished={onPublished} onCancel={onClose} />}
      </DialogContent>
    </Dialog>
  );
}
