/** What is written in the message box and not sent yet, by session. Kept in memory only. */
import { create } from "zustand";

import type { ProviderId, SessionId } from "@kira/ipc";

/** The key of the new-session page's draft, which belongs to no session yet. */
export const NEW_SESSION = "new";

export interface Attachment {
  id: number;
  preview: string;
}

export interface Draft {
  text: string;
  attachments: Attachment[];
  /** Another agent the message is for; `null` for the session's own. */
  guest: ProviderId | null;
  /** It was sent, but could not be delivered. */
  failed: boolean;
}

/** Shared, so a session with nothing written always gets the same object. */
export const EMPTY_DRAFT: Draft = { text: "", attachments: [], guest: null, failed: false };

const isEmpty = (draft: Draft) =>
  draft.text === "" && draft.attachments.length === 0 && draft.guest === null && !draft.failed;

interface DraftState {
  drafts: Record<SessionId, Draft | undefined>;
  /** Changes part of a draft. One left empty is forgotten. */
  update: (key: SessionId, change: (draft: Draft) => Partial<Draft>) => void;
  /** Forgets the draft of a deleted session. */
  drop: (key: SessionId) => void;
}

export const useDrafts = create<DraftState>()((set) => ({
  drafts: {},

  update: (key, change) =>
    set((state) => {
      const draft = state.drafts[key] ?? EMPTY_DRAFT;
      const next = { ...draft, ...change(draft) };
      return { drafts: { ...state.drafts, [key]: isEmpty(next) ? undefined : next } };
    }),

  drop: (key) =>
    set((state) => {
      const drafts = { ...state.drafts };
      delete drafts[key];
      return { drafts };
    }),
}));
