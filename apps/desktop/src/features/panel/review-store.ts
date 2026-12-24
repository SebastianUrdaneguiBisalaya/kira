/** The comments on the diff that wait to be sent to the agent, by session. */
import { create } from "zustand";

import type { ProviderId, SessionId } from "@kira/ipc";

import type { CodeRange } from "./code-range";
import type { LocatedFinding } from "./findings";

export interface ReviewComment extends CodeRange {
  id: string;
  /** Path of the file, as the list of changes names it. */
  path: string;
  /** What will be sent; empty until it is saved for the first time. */
  body: string;
  /** What is being written, or `null` when the comment is not being edited. */
  draft: string | null;
  /** The agent that wrote it; `null` for the user. */
  author: ProviderId | null;
  /** The user wants it sent. What an agent found waits until they choose it. */
  chosen: boolean;
}

interface ReviewState {
  comments: Record<SessionId, ReviewComment[] | undefined>;
  /** The session whose comments are being sent. */
  sending: SessionId | null;
  /** Starts a comment, in place of the ones left empty. */
  start: (session: SessionId, path: string, range: CodeRange) => void;
  /** Adds what an agent found, in place of what it found before and nobody chose. */
  addFindings: (session: SessionId, author: ProviderId, findings: LocatedFinding[]) => void;
  /** Chooses comments to be sent, or leaves them out. */
  choose: (session: SessionId, ids: ReadonlySet<string>, chosen: boolean) => void;
  edit: (session: SessionId, id: string) => void;
  /** Remembers what was written when its editor goes away without saving. */
  keepDraft: (session: SessionId, id: string, draft: string) => void;
  save: (session: SessionId, id: string, body: string) => void;
  /** Leaves the comment as it was last saved; one never saved goes away. */
  cancel: (session: SessionId, id: string) => void;
  remove: (session: SessionId, ids: ReadonlySet<string>) => void;
  setSending: (session: SessionId | null) => void;
}

/** Whether nothing would be lost without it. */
const isBlank = (comment: ReviewComment) =>
  comment.body === "" && (comment.draft ?? "").trim() === "";

/** Whether it will be sent: it was chosen, has text and is not being edited. */
export const isReady = (comment: ReviewComment) =>
  comment.chosen && comment.body !== "" && comment.draft === null;

/** Whether an agent wrote it and the user has not touched it. */
export const isUndecided = (comment: ReviewComment) => !comment.chosen && comment.draft === null;

export const useReview = create<ReviewState>()((set) => {
  const update = (session: SessionId, change: (comments: ReviewComment[]) => ReviewComment[]) =>
    set((state) => ({
      comments: { ...state.comments, [session]: change(state.comments[session] ?? []) },
    }));
  const updateOne = (
    session: SessionId,
    id: string,
    change: (comment: ReviewComment) => ReviewComment,
  ) =>
    update(session, (comments) =>
      comments.map((comment) => (comment.id === id ? change(comment) : comment)),
    );

  return {
    comments: {},
    sending: null,
    start: (session, path, range) =>
      update(session, (comments) => [
        ...comments.filter((comment) => !isBlank(comment)),
        {
          ...range,
          id: crypto.randomUUID(),
          path,
          body: "",
          draft: "",
          author: null,
          chosen: true,
        },
      ]),
    addFindings: (session, author, findings) =>
      update(session, (comments) => [
        ...comments.filter((comment) => comment.author !== author || !isUndecided(comment)),
        ...findings.map(({ path, range, comment }) => ({
          ...range,
          id: crypto.randomUUID(),
          path,
          body: comment.trim(),
          draft: null,
          author,
          chosen: false,
        })),
      ]),
    choose: (session, ids, chosen) =>
      update(session, (comments) =>
        comments.map((comment) => (ids.has(comment.id) ? { ...comment, chosen } : comment)),
      ),
    edit: (session, id) =>
      updateOne(session, id, (comment) => ({ ...comment, draft: comment.body })),
    keepDraft: (session, id, draft) =>
      updateOne(session, id, (comment) =>
        comment.draft === null ? comment : { ...comment, draft },
      ),
    save: (session, id, body) =>
      updateOne(session, id, (comment) => ({ ...comment, body, draft: null, chosen: true })),
    cancel: (session, id) =>
      update(session, (comments) =>
        comments.flatMap((comment) => {
          if (comment.id !== id) {
            return [comment];
          }
          return comment.body === "" ? [] : [{ ...comment, draft: null }];
        }),
      ),
    remove: (session, ids) =>
      update(session, (comments) => comments.filter((comment) => !ids.has(comment.id))),
    setSending: (sending) => set({ sending }),
  };
});
