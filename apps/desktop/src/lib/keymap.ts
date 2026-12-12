/** Every keyboard shortcut of the app, by action. Features bind an action; none writes its own keys. */
import type { Keymap } from "@usehotkeys/core";

/** `mod` is `⌘` on macOS and `Ctrl` elsewhere. */
export const keymap = {
  toggleSidebar: "mod+b",
  togglePanel: "mod+alt+b",
  toggleTerminal: "mod+j",
  openSettings: "mod+,",
  newSession: "mod+n",
  openPalette: "mod+k",
  focusComposer: "mod+l",
  stopSession: "mod+.",
  cycleMode: "shift+tab",
  goBack: "mod+[",
  goForward: "mod+]",
} as const satisfies Keymap;

/** A name in the keymap. */
export type ActionId = keyof typeof keymap;
