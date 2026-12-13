import { notFound } from "next/navigation";

import { source } from "../../../../features/docs/source";

const frontmatter = /^---\r?\n[\s\S]*?\r?\n---\r?\n/;

/** The Markdown of a docs page, for its copy button. */
export async function GET(_request: Request, { params }: RouteContext<"/llms.mdx/docs/[[...slug]]">) {
  const { slug } = await params;
  const page = source.getPage(slug);
  if (!page) notFound();

  const mdx = await page.data.getText("raw");
  return new Response(`# ${page.data.title}\n\n${mdx.replace(frontmatter, "").trim()}\n`, {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });
}

export function generateStaticParams() {
  return source.generateParams();
}
