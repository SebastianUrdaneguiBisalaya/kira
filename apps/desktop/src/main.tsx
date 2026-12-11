import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { TooltipProvider } from "@kira/ui/components/tooltip";

import { App } from "./app";

import "@kira/ui/globals.css";

const root = document.getElementById("root");

if (root) {
  createRoot(root).render(
    <StrictMode>
      <TooltipProvider>
        <App />
      </TooltipProvider>
    </StrictMode>,
  );
}
