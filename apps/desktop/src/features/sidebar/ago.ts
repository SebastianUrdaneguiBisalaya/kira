import type { MessageKey } from "@kira/i18n";

/** How long ago `time` was, as a message key and its count, for a short label like `2h`. */
export function ago(time: number, now: number): { key: MessageKey; count: number } {
  const minutes = Math.floor((now - time) / 60_000);
  if (minutes < 1) {
    return { key: "sidebar.ago.now", count: 0 };
  }
  if (minutes < 60) {
    return { key: "sidebar.ago.minutes", count: minutes };
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 24) {
    return { key: "sidebar.ago.hours", count: hours };
  }
  return { key: "sidebar.ago.days", count: Math.floor(hours / 24) };
}
