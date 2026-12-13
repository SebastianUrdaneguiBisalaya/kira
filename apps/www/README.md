# Kira website

The landing page and documentation of [Kira](../../README.md), built with [Next.js](https://nextjs.org) and Tailwind CSS.

## Development

Dependencies live in the root `node_modules`. Install once from the repository root:

```sh
bun install
make www
```

The site runs at <http://localhost:3000>.

| Command | What it does |
| --- | --- |
| `make www` | Development server |
| `bun run --cwd apps/www build` | Production build |
| `bun run --cwd apps/www start` | Serve the production build |
| `make check` | Lint, format and type checks of the whole monorepo |

## Structure

```
content/docs/          the documentation pages (MDX) and their order (meta.json)
src/app/
  (landing)/           the landing page and its styles, dark only
  docs/                the documentation (/docs), light and dark, with Fumadocs
  api/search/          documentation search
  llms.mdx/            Markdown of each documentation page
  global-not-found.tsx 404 of every unknown address
  site.ts              name, description and address of the site
  opengraph-image.tsx  social card
  robots.ts, sitemap.ts
  favicon.ico, apple-icon.png
```

## Configuration

| Variable | Purpose |
| --- | --- |
| `NEXT_PUBLIC_SITE_URL` | Public address, used in canonical links, the sitemap and social cards. Defaults to the Vercel production address, or `http://localhost:3000`. |

## Fonts

Manrope for text and headings and Cascadia Code for code, in the landing page and the docs, bundled
through `@fontsource-variable`. The app window drawn on the landing page uses Space Grotesk for its
headings, like the app.
