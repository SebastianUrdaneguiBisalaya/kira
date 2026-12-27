import type { Metadata, Viewport } from "next";

import { site } from "../site";

import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL(site.url),
  title: { default: site.title, template: `%s · ${site.name}` },
  description: site.description,
  applicationName: site.name,
  authors: [site.author],
  creator: site.author.name,
  category: "developer tools",
  keywords: [
    "coding agent",
    "agentic development environment",
    "Claude Code desktop app",
    "Codex desktop app",
    "Antigravity CLI desktop app",
    "OpenCode desktop app",
    "git worktrees",
    "local-first",
    "GitHub pull requests",
    "Tauri",
    "open source",
  ],
  alternates: { canonical: "/" },
  openGraph: {
    type: "website",
    url: "/",
    siteName: site.name,
    title: site.title,
    description: site.description,
    locale: "en_US",
  },
  twitter: { card: "summary_large_image", title: site.title, description: site.description },
  robots: { index: true, follow: true },
};

export const viewport: Viewport = { themeColor: "#070708", colorScheme: "dark" };

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    // Browser extensions add attributes to this element before React loads, which is not a mismatch
    // of ours. This covers only the element itself, not what is inside.
    <html lang="en" className="dark" data-scroll-behavior="smooth" suppressHydrationWarning>
      <body className="antialiased">{children}</body>
    </html>
  );
}
