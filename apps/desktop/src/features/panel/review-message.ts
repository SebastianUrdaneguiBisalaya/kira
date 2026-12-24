/** Sends the comments on the diff to the agent of the session. */
import type { SessionId } from "@kira/ipc";

import { sendMessage } from "../chat/send";
import { text } from "../preferences/store";
import type { CodeRange } from "./code-range";
import { useDiff } from "./diff-store";
import { isReady, useReview } from "./review-store";
import type { ReviewComment } from "./review-store";

/** "Line 4", "Lines 4–8", or the same for removed lines. */
export function placeOf({ from, to, removed }: Pick<CodeRange, "from" | "to" | "removed">) {
  if (from === to) {
    return text(removed ? "review.place.removedLine" : "review.place.line", { line: from });
  }
  return text(removed ? "review.place.removedLines" : "review.place.lines", { from, to });
}

/** A fence longer than any in the code, so the code cannot close it. */
function fenced(code: string) {
  const longest = Math.max(2, ...(code.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}diff\n${code}\n${fence}`;
}

function messageOf(comments: ReviewComment[]) {
  const ordered = [...comments];
  ordered.sort((a, b) => a.path.localeCompare(b.path) || a.from - b.from);
  return [
    text("review.message"),
    ...ordered.map(
      (comment) =>
        `\`${comment.path}\` · ${placeOf(comment)}\n${fenced(comment.code)}\n${comment.body}`,
    ),
  ].join("\n\n");
}

/**
 * Sends the saved comments of a session as one message, and forgets them once it went. The ones
 * being edited stay.
 *
 * # Errors
 *
 * Rejects if the message cannot be sent; the comments are kept.
 */
export async function sendReview(session: SessionId) {
  const { comments, sending, setSending, remove } = useReview.getState();
  const ready = (comments[session] ?? []).filter(isReady);
  if (sending !== null || ready.length === 0) {
    return;
  }
  setSending(session);
  try {
    // The session exists, so there is nothing to create or open.
    await sendMessage(session, messageOf(ready), [], null, () => {});
    remove(session, new Set(ready.map((comment) => comment.id)));
    // What the agent answers is behind the diff.
    if (useDiff.getState().shown?.session === session) {
      useDiff.getState().close();
    }
  } finally {
    setSending(null);
  }
}
