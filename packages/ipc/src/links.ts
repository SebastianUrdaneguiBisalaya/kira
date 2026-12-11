import { invoke } from "@tauri-apps/api/core";

/** Links the user opens from the app. */
export const links = {
  /** Opens an `http` or `https` link in the system browser; the backend refuses anything else. */
  open: (url: string) => invoke<void>("open_link", { url }),
};
