# Kira website

The landing page of [Kira](../../README.md), built with [Next.js](https://nextjs.org) and Tailwind CSS.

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
src/app/
  layout.tsx           fonts and metadata
  page.tsx             the landing page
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

The same as the desktop app, loaded with `next/font`: Manrope for text, Space Grotesk for headings
and Cascadia Code for code.
