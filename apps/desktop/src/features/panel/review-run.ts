/** Reviews of a session's changes by another agent: the ones running and how the last ones ended. */
import { create } from "zustand";

import { sessions } from "@kira/ipc";
import type { SessionId, SessionRecord } from "@kira/ipc";

import type { GuestOption } from "../agents/use-guests";
import { useReview } from "./review-store";

/** `name` is how the reviewer calls itself. */
export type ReviewRun =
  | { state: "running"; name: string }
  | { state: "done"; name: string; found: number; partial: boolean }
  | { state: "failed"; name: string; reason: string };

interface ReviewRuns {
  runs: Record<SessionId, ReviewRun | undefined>;
}

export const useReviewRuns = create<ReviewRuns>()(() => ({ runs: {} }));

const set = (session: SessionId, run: ReviewRun | undefined) =>
  useReviewRuns.setState((state) => ({ runs: { ...state.runs, [session]: run } }));

const reasonOf = (error: unknown) =>
  (error as { message?: string } | null)?.message ?? String(error);

/** Asks another agent to review the changes. What it finds waits as comments on the diff. */
export async function startReview(session: SessionRecord, { id, name, choice }: GuestOption) {
  if (useReviewRuns.getState().runs[session.id]?.state === "running") {
    return;
  }
  set(session.id, { state: "running", name });
  try {
    const review = await sessions.review(session.id, id, {
      model: choice.model,
      effort: choice.effort,
    });
    if (!review) {
      // The user stopped it.
      set(session.id, undefined);
      return;
    }
    const { locate } = await import("./findings");
    const located = await locate(session.workingDir, review.findings);
    useReview.getState().addFindings(session.id, id, located);
    set(session.id, { state: "done", name, found: located.length, partial: review.partial });
  } catch (error) {
    console.error(error);
    set(session.id, { state: "failed", name, reason: reasonOf(error) });
  }
}
