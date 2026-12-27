import { ArrowDownIcon } from "lucide-react";
import { Fragment, useEffect, useMemo, useRef } from "react";

import type { ExtensionUse, SessionId } from "@kira/ipc";
import {
  MessageScroller,
  MessageScrollerButton,
  MessageScrollerContent,
  MessageScrollerItem,
  MessageScrollerProvider,
  MessageScrollerViewport,
} from "@kira/ui/components/message-scroller";

import { useText } from "../preferences/store";
import { QuietItem, RetryRow } from "./activity-notice";
import { ApprovalCard } from "./approval-card";
import { ExtensionChips } from "./extension-chips";
import { GuestAnswer } from "./guest-answer";
import { ItemRow, PendingRow } from "./item-row";
import { QuestionForm } from "./question-form";
import { RestoreButton } from "./restore-button";
import { RevealMessage } from "./reveal-message";
import { useChat } from "./store";
import type { Chat, Item } from "./store";
import { TaskCard } from "./task-card";

/** How close to the top of the history, in pixels, the next older page starts loading. */
const NEAR_TOP = 300;

/**
 * Draws a message of the history even off screen. With an estimated height, what an older page
 * adds above grows once it is drawn, and pushes down what the user is reading.
 */
const REAL_HEIGHT = "[content-visibility:visible]";

/** The restore action of a message, when the session has git and a point was saved before it. */
function RestoreAction({
  session,
  points,
  messageId,
  disabled,
}: {
  session: SessionId;
  points: Chat["points"];
  messageId: number;
  disabled: boolean;
}) {
  const point = points?.[messageId];
  return point === undefined ? null : (
    <div className="flex justify-end">
      <RestoreButton session={session} point={point} disabled={disabled} />
    </div>
  );
}

/** What was said to a guest agent or by one in older versions, which is no part of the turns of the session's own. */
const isAside = (item: Item | undefined) =>
  (item?.kind === "user" || item?.kind === "assistant") && item.guest !== null;

/** The conversation: history by pages, the live turn, approvals, questions, following the end as text streams. */
export function Timeline({ id, chat }: { id: SessionId; chat: Chat }) {
  const t = useText();
  const loadOlder = useChat((state) => state.loadOlder);
  const viewport = useRef<HTMLDivElement>(null);
  const older = chat.older !== null;
  const working = chat.state === "working";
  // Between the message and the agent's first sign, and between tools, nothing on screen shows
  // that it works: a line says so, until something live takes its place.
  const last = chat.items.at(-1);
  const showsActivity =
    (last?.kind === "assistant" && last.streaming) ||
    (last?.kind === "reasoning" && last.seconds === null) ||
    (last?.kind === "tool" && last.status === "running") ||
    (last?.kind === "task" && last.task.state === "working");
  const retry = working ? chat.retry : null;
  const pending = working && !retry && chat.permissions.length === 0 && !showsActivity;
  // While others work on its tasks, the agent may only be waiting for them.
  const delegates = chat.subagents.some((subagent) => subagent.agent !== null);

  // Chips go after the last item of each turn: where the next message of the user begins.
  const rows = useMemo(() => {
    const result: { item: Item; uses?: ExtensionUse[] }[] = [];
    let turn: number | null = null;
    // The next item of the session's own agent or for it, found from the end.
    const following: (Item | undefined)[] = [];
    let next: Item | undefined;
    for (let index = chat.items.length - 1; index >= 0; index -= 1) {
      following[index] = next;
      const item = chat.items[index];
      next = isAside(item) ? next : item;
    }
    chat.items.forEach((item, index) => {
      if (isAside(item)) {
        result.push({ item });
        return;
      }
      if (item.kind === "user") {
        turn = item.messageId;
      }
      const after = following[index];
      const ends = after === undefined || after.kind === "user";
      const uses = ends && turn !== null ? chat.extensions[turn] : undefined;
      result.push({ item, uses: uses && uses.length > 0 ? uses : undefined });
    });
    return result;
  }, [chat.items, chat.extensions]);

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
      <RevealMessage id={id} />
      <MessageScroller>
        <MessageScrollerViewport
          ref={viewport}
          preserveScrollOnPrepend
          className="[scrollbar-gutter:stable] overflow-x-hidden"
          onScroll={(event) => {
            if (older && event.currentTarget.scrollTop < NEAR_TOP) {
              more();
            }
          }}
        >
          <MessageScrollerContent className="mx-auto w-full max-w-3xl gap-3 px-4 py-4">
            {rows.map(({ item, uses }) => (
              <Fragment key={item.key}>
                <MessageScrollerItem messageId={item.key} className={REAL_HEIGHT}>
                  {item.kind === "assistant" && item.guest !== null ? (
                    <GuestAnswer agent={item.guest} text={item.text} />
                  ) : item.kind === "task" ? (
                    <TaskCard session={id} task={item.task} />
                  ) : (
                    <ItemRow item={item} />
                  )}
                  {item.kind === "user" && item.messageId !== null && (
                    <RestoreAction
                      session={id}
                      points={chat.points}
                      messageId={item.messageId}
                      disabled={working}
                    />
                  )}
                </MessageScrollerItem>
                {uses && (
                  <MessageScrollerItem messageId={`${item.key}-uses`} className={REAL_HEIGHT}>
                    <ExtensionChips uses={uses} />
                  </MessageScrollerItem>
                )}
              </Fragment>
            ))}
            {pending && (
              <MessageScrollerItem messageId="pending">
                <PendingRow />
              </MessageScrollerItem>
            )}
            {retry && (
              <MessageScrollerItem messageId="retry">
                <RetryRow reason={retry.reason} />
              </MessageScrollerItem>
            )}
            {working && !delegates && <QuietItem since={chat.activeAt} />}
            {chat.permissions.map((request) => (
              <MessageScrollerItem key={request.id} messageId={request.id}>
                <ApprovalCard session={id} request={request} subagents={chat.subagents} />
              </MessageScrollerItem>
            ))}
            {chat.questions.map((request) => (
              <MessageScrollerItem key={request.id} messageId={request.id}>
                <QuestionForm session={id} request={request} subagents={chat.subagents} />
              </MessageScrollerItem>
            ))}
            {chat.queued.map((item) => (
              <MessageScrollerItem key={item.key} messageId={item.key}>
                <div className="opacity-60">
                  <ItemRow item={item} />
                </div>
                <p className="mt-1 text-right text-xs text-muted-foreground">{t("chat.queued")}</p>
              </MessageScrollerItem>
            ))}
          </MessageScrollerContent>
        </MessageScrollerViewport>
        {/* Children replace the button's own icon, so the icon is drawn here. */}
        <MessageScrollerButton>
          <ArrowDownIcon />
          <span className="sr-only">{t("chat.goToEnd")}</span>
        </MessageScrollerButton>
      </MessageScroller>
    </MessageScrollerProvider>
  );
}
