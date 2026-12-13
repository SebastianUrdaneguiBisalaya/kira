import { createMDX } from "fumadocs-mdx/next";
import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // `next dev` would write its own AGENTS.md here; the one at the root is the only one.
  agentRules: false,
  experimental: { agentUpgrade: false },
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
