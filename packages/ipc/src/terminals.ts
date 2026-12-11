import { Channel, invoke } from "@tauri-apps/api/core";

import type { Size } from "./bindings";

/** Integrated terminals. */
export const terminals = {
  /** Opens the user's shell in `dir` and resolves to its id. */
  open: (
    dir: string,
    size: Size,
    onOutput: (bytes: Uint8Array) => void,
    onExit: (code: number) => void,
  ) => {
    const output = new Channel<ArrayBuffer | number>();
    output.onmessage = (message) => {
      if (typeof message === "number") {
        onExit(message);
      } else {
        onOutput(new Uint8Array(message));
      }
    };
    return invoke<number>("terminal_open", { dir, size, output });
  },
  write: (id: number, data: string) => invoke<void>("terminal_write", { id, data }),
  resize: (id: number, size: Size) => invoke<void>("terminal_resize", { id, size }),
  close: (id: number) => invoke<void>("terminal_close", { id }),
};
