import { useNavigate } from "@tanstack/react-router";
import { BellIcon } from "lucide-react";
import { useCallback, useState } from "react";

import { Button } from "@kira/ui/components/button";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";
import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

import { useText } from "../preferences/store";
import { ago } from "../sidebar/ago";
import { useNotifications } from "./store";
import type { Notification } from "./store";

/** One row: what happened, and when. Opens its target. */
function Row({
  item,
  now,
  onOpen,
}: {
  item: Notification;
  now: number;
  onOpen: (item: Notification) => void;
}) {
  const t = useText();
  const { target } = item;
  const label =
    target.kind === "session"
      ? t(target.state === "waiting" ? "notification.waiting" : "notification.finished")
      : target.kind === "issue"
        ? t("notifications.issue")
        : target.passed === undefined
          ? t("notifications.pull")
          : t(target.passed ? "notifications.checks.passed" : "notifications.checks.failed");
  const time = ago(item.at, now);
  return (
    <li>
      <button
        type="button"
        onClick={() => onOpen(item)}
        className="flex w-full items-start gap-2 rounded-md px-2 py-1.5 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
      >
        <span
          aria-hidden
          className={`mt-1.5 size-2 shrink-0 rounded-full ${item.read ? "" : "bg-primary"}`}
        />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className={`truncate text-sm ${item.read ? "text-muted-foreground" : ""}`}>
            {item.title}
          </span>
          <span className="truncate text-xs text-muted-foreground">{label}</span>
        </span>
        <span className="shrink-0 text-xs text-muted-foreground">
          {t(time.key, { count: time.count })}
        </span>
      </button>
    </li>
  );
}

/** The bell of the menu bar: a dot while something is unread, and the list in a popover. */
export function NotificationsMenu() {
  const t = useText();
  const [open, setOpen] = useState(false);
  // Read when the list opens, so the ages are right without a timer.
  const [now, setNow] = useState(0);
  const onOpenChange = useCallback((next: boolean) => {
    setNow(Date.now());
    setOpen(next);
  }, []);
  const navigate = useNavigate();
  const items = useNotifications((state) => state.items);
  const unreadCount = useNotifications((state) => state.items.filter((item) => !item.read).length);
  const unread = unreadCount > 0;
  const markRead = useNotifications((state) => state.markRead);
  const markAllRead = useNotifications((state) => state.markAllRead);

  const openItem = useCallback(
    (item: Notification) => {
      markRead(item.id);
      setOpen(false);
      const { target } = item;
      if (target.kind === "session") {
        void navigate({ to: "/sessions/$sessionId", params: { sessionId: target.sessionId } });
      } else {
        void navigate({
          to: "/github/$projectId",
          params: { projectId: target.projectId },
          search: { kind: target.kind === "issue" ? "issues" : "pulls", number: target.number },
        });
      }
    },
    [markRead, navigate],
  );

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <Tooltip>
        <TooltipTrigger
          render={
            <PopoverTrigger
              render={
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t("menuBar.notifications")}
                  className="relative"
                />
              }
            />
          }
        >
          <BellIcon />
          {unread && (
            <span className="absolute -top-0.5 -right-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-2xs leading-none font-medium text-primary-foreground ring-2 ring-background">
              <span aria-hidden>{unreadCount > 9 ? "9+" : unreadCount}</span>
              <span className="sr-only">{t("notifications.unread", { count: unreadCount })}</span>
            </span>
          )}
        </TooltipTrigger>
        <TooltipContent side="bottom">{t("menuBar.notifications")}</TooltipContent>
      </Tooltip>
      <PopoverContent align="end" className="w-80 gap-1 p-2">
        <div className="flex items-center justify-between px-2">
          <span className="text-sm font-medium">{t("menuBar.notifications")}</span>
          <Button variant="ghost" size="xs" disabled={!unread} onClick={markAllRead}>
            {t("notifications.markAllRead")}
          </Button>
        </div>
        {items.length === 0 ? (
          <p className="px-2 py-4 text-sm text-muted-foreground">{t("notifications.empty")}</p>
        ) : (
          <ul className="max-h-96 [scrollbar-gutter:stable] overflow-auto">
            {items.map((item) => (
              <Row key={item.id} item={item} now={now} onOpen={openItem} />
            ))}
          </ul>
        )}
      </PopoverContent>
    </Popover>
  );
}
