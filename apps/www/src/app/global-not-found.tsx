import type { Metadata, Viewport } from "next";

import { NotFound } from "../features/not-found/not-found";
import { site } from "./site";

import "./(landing)/globals.css";

export const metadata: Metadata = {
  metadataBase: new URL(site.url),
  title: `Page not found · ${site.name}`,
};

export const viewport: Viewport = { themeColor: "#0a0a0a", colorScheme: "dark" };

/**
 * The 404 of every unknown address. It renders its own document because the
 * landing page and the docs have separate root layouts.
 */
export default function GlobalNotFound() {
  return (
    // As in the landing page: browser extensions add attributes to this element.
    <html lang="en" className="dark" suppressHydrationWarning>
      <body className="antialiased">
        <NotFound />
      </body>
    </html>
  );
}
