import { useEffect, useRef } from "react";

import type { SessionId } from "@kira/ipc";
import {
  MessageScroller,
  MessageScrollerButton,
  MessageScrollerContent,
  MessageScrollerItem,
  MessageScrollerProvider,
  MessageScrollerViewport,
} from "@kira/ui/components/message-scroller";

import { useText } from "../preferences/store";
import { ApprovalCard } from "./approval-card";
import { ItemRow } from "./item-row";
import { useChat } from "./store";
import type { Chat } from "./store";

/** How close to the top of the history, in pixels, the next older page starts loading. */
const NEAR_TOP = 300;

/** The conversation: history by pages, the live turn, approvals, following the end as text streams. */
export function Timeline({ id, chat }: { id: SessionId; chat: Chat }) {
  const t = useText();
  const loadOlder = useChat((state) => state.loadOlder);
  const viewport = useRef<HTMLDivElement>(null);
  const older = chat.older !== null;

  const more = () => {
    loadOlder(id).catch((error: unknown) => console.error(error));
  };

  // A page that does not fill the viewport brings the next one.
  useEffect(() => {
    const element = viewport.current;
    if (!element || !older) {
      return undefined;
    }
    const check = () => {
      if (element.scrollHeight <= element.clientHeight + NEAR_TOP) {
        loadOlder(id).catch((error: unknown) => console.error(error));
      }
    };
    const observer = new ResizeObserver(check);
    observer.observe(element);
    if (element.firstElementChild) {
      observer.observe(element.firstElementChild);
    }
    return () => observer.disconnect();
  }, [id, older, loadOlder]);

  return (
    <MessageScrollerProvider key={id} autoScroll defaultScrollPosition="end">
      <MessageScroller>
        <MessageScrollerViewport
          ref={viewport}
          preserveScrollOnPrepend
          className="[scrollbar-gutter:stable]"
          onScroll={(event) => {
            if (older && event.currentTarget.scrollTop < NEAR_TOP) {
              more();
            }
          }}
        >
          <MessageScrollerContent className="mx-auto w-full max-w-3xl gap-3 px-4 py-4">
            {chat.items.map((item) => (
              <MessageScrollerItem key={item.key} messageId={item.key}>
                <ItemRow item={item} />
              </MessageScrollerItem>
            ))}
            {chat.permissions.map((request) => (
              <MessageScrollerItem key={request.id} messageId={request.id}>
                <ApprovalCard session={id} request={request} subagents={chat.subagents} />
              </MessageScrollerItem>
            ))}
          </MessageScrollerContent>
        </MessageScrollerViewport>
        <MessageScrollerButton>
          <span className="sr-only">{t("chat.goToEnd")}</span>
        </MessageScrollerButton>
      </MessageScroller>
    </MessageScrollerProvider>
  );
}
