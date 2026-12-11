import type { en } from "./en";

export type MessageKey = keyof typeof en;

/** A complete translation. A missing or unknown key fails the typecheck. */
export type Messages = Record<MessageKey, string>;
