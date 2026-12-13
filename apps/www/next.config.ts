import { createMDX } from "fumadocs-mdx/next";
import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // `next dev` would write its own AGENTS.md here; the one at the root is the only one.
  agentRules: false,
  // One 404 for every root layout: `app/global-not-found.tsx`.
  experimental: { agentUpgrade: false, globalNotFound: true },
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

/** Compiles the MDX pages of `content/docs`. */
const withMDX = createMDX();

export default withMDX(nextConfig);
