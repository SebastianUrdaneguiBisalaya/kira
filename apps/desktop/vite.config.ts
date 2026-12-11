import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import type { Plugin } from "vite";

/** Loads react-scan before React, only on the development server. */
const reactScan: Plugin = {
  name: "kira-react-scan",
  apply: "serve",
  transformIndexHtml: () => [
    {
      tag: "script",
      attrs: { type: "module", src: "/src/react-scan.ts" },
      injectTo: "head-prepend",
    },
  ],
};

export default defineConfig({
  plugins: [reactScan, react(), tailwindcss()],
  clearScreen: false,
  // Tauri expects a fixed port.
  server: { port: 1420, strictPort: true },
});
