import { ask, open } from "@tauri-apps/plugin-dialog";

/** Native dialogs. Their texts come from the caller, already translated. */
export const dialogs = {
  /** Resolves to `null` if the user cancels. */
  pickFolder: (title: string) => open({ directory: true, title }),
  /** A yes or no question. */
  confirm: (message: string, title: string) => ask(message, { title, kind: "warning" }),
};
