/** What a pull request asks to fix, as a list to choose from and as a message for the agent. */
import type { Feedback, FeedbackComment, ReviewThread } from "@kira/ipc";

import { text } from "../../preferences/store";
import { fenced } from "../fenced";

/** One thing that can be sent to the agent. */
export interface FeedbackItem {
  id: string;
  group: "failures" | "comments" | "threads";
  title: string;
  /** Its start, to recognize it. */
  summary: string;
  /** Whether it is chosen at first. */
  suggested: boolean;
  /** How it is told to the agent. */
  message: string;
}

const authorOf = (comment: FeedbackComment) => comment.author ?? text("panel.pr.unknownAuthor");

/** Marks what others wrote as a quote, so it is not read as the user's own words. */
const quoted = (body: string) =>
  body
    .trim()
    .split("\n")
    .map((line) => `> ${line}`)
    .join("\n");

function placeOf(thread: ReviewThread) {
  const place = thread.line === null ? thread.path : `${thread.path}:${thread.line}`;
  return thread.outdated ? `${place} · ${text("review.outdated")}` : place;
}

export function itemsOf({ failures, comments, threads }: Feedback): FeedbackItem[] {
  return [
    ...failures.map((failure, index): FeedbackItem => {
      const title = text("panel.pr.fix.check", { name: failure.name });
      const log = failure.log
        ? fenced(`${failure.log.truncated ? "…\n" : ""}${failure.log.text}`)
        : text("panel.pr.fix.noLog");
      return {
        id: `failure-${index}`,
        group: "failures",
        title: failure.name,
        summary: failure.log ? "" : text("panel.pr.fix.noLog"),
        suggested: true,
        message: [`## ${title}`, failure.url, log].filter(Boolean).join("\n\n"),
      };
    }),
    ...threads.map((thread, index): FeedbackItem => {
      const said = thread.comments.map(
        (comment) => `${authorOf(comment)}:\n${quoted(comment.body)}`,
      );
      return {
        id: `thread-${index}`,
        group: "threads",
        title: placeOf(thread),
        summary: thread.comments[0]?.body ?? "",
        suggested: true,
        message: [`## ${placeOf(thread)}`, ...said].join("\n\n"),
      };
    }),
    ...comments.map((comment, index): FeedbackItem => {
      const title = text("panel.pr.fix.comment", { author: authorOf(comment) });
      return {
        id: `comment-${index}`,
        group: "comments",
        title: authorOf(comment),
        summary: comment.body,
        // Apps mostly leave reports here; what they ask to fix goes on the lines.
        suggested: !comment.bot,
        message: `## ${title}\n\n${quoted(comment.body)}`,
      };
    }),
  ];
}

export const messageOf = (number: number, items: FeedbackItem[]) =>
  [text("panel.pr.fix.message", { number }), ...items.map((item) => item.message)].join("\n\n");
