import { DocsLayout } from "fumadocs-ui/layouts/spacious";
import { RootProvider } from "fumadocs-ui/provider/next";
import type { Metadata } from "next";

import { layoutOptions } from "../../features/docs/layout-options";
import { source } from "../../features/docs/source";
import { site } from "../site";

import "./docs.css";

export const metadata: Metadata = {
  metadataBase: new URL(site.url),
  title: { default: `${site.name} Docs`, template: `%s · ${site.name} Docs` },
  applicationName: site.name,
  authors: [site.author],
};

/**
 * A root layout of its own: the docs have a light and a dark theme and their
 * own styles, while the landing page is dark only.
 */
export default function DocsRootLayout({ children }: LayoutProps<"/docs">) {
  return (
    // The theme script sets the class of `html` before React hydrates.
    <html lang="en" suppressHydrationWarning>
      <body className="flex min-h-screen flex-col antialiased">
        <RootProvider>
          <DocsLayout tree={source.getPageTree()} {...layoutOptions}>
            {children}
          </DocsLayout>
        </RootProvider>
      </body>
    </html>
  );
}
