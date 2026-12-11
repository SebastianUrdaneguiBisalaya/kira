import { RouterProvider } from "@tanstack/react-router";
import { HotkeysProvider } from "@usehotkeys/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { keymap } from "#lib/keymap";
import { TooltipProvider } from "@kira/ui/components/tooltip";

import { router } from "./router";

import "@kira/ui/globals.css";

const root = document.getElementById("root");

if (root) {
  createRoot(root).render(
    <StrictMode>
      <HotkeysProvider options={{ keymap }}>
        <TooltipProvider>
          <RouterProvider router={router} />
        </TooltipProvider>
      </HotkeysProvider>
    </StrictMode>,
  );
}
