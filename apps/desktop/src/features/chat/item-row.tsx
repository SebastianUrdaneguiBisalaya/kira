import { BrainIcon, CheckIcon, LoaderCircleIcon, TriangleAlertIcon, XIcon } from "lucide-react";
import { Fragment, memo, useMemo } from "react";

import { Markdown } from "#components/markdown";
import { Badge } from "@kira/ui/components/badge";
import { Bubble, BubbleContent } from "@kira/ui/components/bubble";
import { Message, MessageContent } from "@kira/ui/components/message";
import {
  Trace,
  TraceCollapsible,
  TraceCollapsibleContent,
  TraceCollapsibleTrigger,
  TraceDescription,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@kira/ui/components/trace";

import { useProviders } from "../agents/store";
import { useText } from "../preferences/store";
import { AgentName } from "./agent-name";
import { AgentPill } from "./agent-pill";
import { findMentions } from "./mentions";
import type { Mention } from "./mentions";
import type { Item, UserItem } from "./store";

type Tool = Extract<Item, { kind: "tool" }>;
type Reasoning = Extract<Item, { kind: "reasoning" }>;

/** The agent's thinking: shimmering while it goes on, "Thought for Xs" after, its text one click away. */
function ReasoningBlock({ item }: { item: Reasoning }) {
  const t = useText();
  const thinking = item.seconds === null;
  return (
    <TraceCollapsible>
      <TraceCollapsibleTrigger>
        <TraceLine status={thinking ? "running" : undefined}>
          <TraceIcon>
            <BrainIcon />
          </TraceIcon>
          <TraceTitle>
            {thinking
              ? t("chat.reasoning.thinking")
              : t("chat.reasoning.thought", { seconds: item.seconds ?? 0 })}
          </TraceTitle>
        </TraceLine>
      </TraceCollapsibleTrigger>
      <TraceCollapsibleContent>
        <Markdown text={item.text} />
      </TraceCollapsibleContent>
    </TraceCollapsible>
  );
}

/** Shown while the agent works and nothing else on screen says so, such as before its first word. */
export function PendingRow() {
  const t = useText();
  return (
    <Trace>
      <TraceLine status="running">
        <TraceIcon>
          <BrainIcon />
        </TraceIcon>
        <TraceTitle>{t("chat.reasoning.thinking")}</TraceTitle>
      </TraceLine>
    </Trace>
  );
}

/** One tool call: what it is and what it touches, shimmering while it runs. */
function ToolLine({ item }: { item: Tool }) {
  const t = useText();
  const icon =
    item.status === "running" ? (
      <LoaderCircleIcon className="animate-spin" />
    ) : item.status === "failed" ? (
      <XIcon />
    ) : (
      <CheckIcon />
    );
  const line = (
    <TraceLine
      className="items-start"
      status={
        item.status === "running" ? "running" : item.status === "failed" ? "error" : undefined
      }
      title={item.status === "failed" ? t("chat.tool.failed") : undefined}
    >
      <TraceIcon className="mt-0.5">{icon}</TraceIcon>
      {/* One run of text, so a long command goes on under the name instead of widening the chat. */}
      <span className="min-w-0 wrap-anywhere">
        <TraceTitle
          className={item.status === "running" ? "shimmer whitespace-normal" : "whitespace-normal"}
        >
          {item.name}
        </TraceTitle>{" "}
        <TraceDescription>{item.summary}</TraceDescription>
      </span>
    </TraceLine>
  );
  // What the call printed, or a skill's instructions, stays closed until the user opens it.
  if (item.detail !== null) {
    return (
      <TraceCollapsible>
        <TraceCollapsibleTrigger className="items-start *:data-[slot=trace-icon]:mt-0.5">
          {line}
        </TraceCollapsibleTrigger>
        <TraceCollapsibleContent>
          {item.markdown ? (
            <Markdown text={item.detail} />
          ) : (
            <pre className="max-h-64 [scrollbar-gutter:stable] overflow-auto rounded-md bg-muted/50 p-2 font-mono text-xs whitespace-pre-wrap">
              {item.detail}
            </pre>
          )}
        </TraceCollapsibleContent>
      </TraceCollapsible>
    );
  }
  return <Trace>{line}</Trace>;
}

/** What the user wrote, with the agents it mentions as pills. */
function UserText({ text, mentions }: { text: string; mentions: Mention[] }) {
  return (
    <>
      {mentions.map((mention, index) => (
        <Fragment key={mention.start}>
          {text.slice(mentions[index - 1]?.end ?? 0, mention.start)}
          <AgentPill agent={mention.agent} />
        </Fragment>
      ))}
      {text.slice(mentions.at(-1)?.end ?? 0)}
    </>
  );
}

/** A message of the user. */
function UserRow({ item }: { item: UserItem }) {
  const t = useText();
  const { guest, text, notStarted } = item;
  const names = useProviders()?.names;
  const mentions = useMemo(
    () => findMentions(text, new Set([...Object.keys(names ?? {}), ...(guest ? [guest] : [])])),
    [text, names, guest],
  );
  return (
    <Message align="end">
      <MessageContent>
        {/* Messages of older versions do not name in their text the agent they were for. */}
        {guest !== null && !mentions.some((mention) => mention.agent === guest) && (
          <Badge variant="outline" className="self-end">
            <AgentName agent={guest} />
          </Badge>
        )}
        <Bubble align="end" variant="secondary">
          <BubbleContent className="whitespace-pre-wrap">
            <UserText text={text} mentions={mentions} />
          </BubbleContent>
        </Bubble>
        {notStarted.length > 0 && (
          <p className="flex items-center gap-1.5 self-end text-xs text-warning">
            <TriangleAlertIcon className="size-3.5 shrink-0" />
            {t("chat.mention.notStarted", {
              names: notStarted.map((agent) => names?.[agent] ?? agent).join(", "),
            })}
          </p>
        )}
      </MessageContent>
    </Message>
  );
}

/** One row of the timeline. Memoized: only the row whose item changed renders again. */
export const ItemRow = memo(function ItemRow({ item }: { item: Exclude<Item, { kind: "task" }> }) {
  switch (item.kind) {
    case "user":
      return <UserRow item={item} />;
    case "assistant":
      return (
        <Message>
          <MessageContent>
            <Bubble variant="ghost">
              <BubbleContent>
                <Markdown text={item.text} />
              </BubbleContent>
            </Bubble>
          </MessageContent>
        </Message>
      );
    case "reasoning":
      return <ReasoningBlock item={item} />;
    case "tool":
      return <ToolLine item={item} />;
    case "failure":
      return (
        <Message>
          <MessageContent>
            <Bubble variant="destructive">
              <BubbleContent className="whitespace-pre-wrap">{item.message}</BubbleContent>
            </Bubble>
          </MessageContent>
        </Message>
      );
  }
});
