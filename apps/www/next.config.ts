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

export default nextConfig;
