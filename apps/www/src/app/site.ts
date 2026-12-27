/** What the site says about Kira, shared by its metadata, sitemap and social image. */
export const site = {
  name: "Kira",
  title: "Kira — a local-first desktop environment for coding agents",
  description:
    "Kira is a desktop app for macOS and Windows, with Linux coming soon, that puts a chat-first interface over the coding agents you already have installed: Claude Code, Codex, Antigravity CLI and OpenCode. Run parallel sessions in git worktrees, review changes, and handle issues and pull requests, with your own sign-in and no telemetry.",
  repository: "https://github.com/SebastianUrdaneguiBisalaya/kira",
  author: {
    name: "Sebastian Urdanegui Bisalaya",
    url: "https://sebastianurdanegui.com",
  },
  // Set `NEXT_PUBLIC_SITE_URL` to the public address. Vercel's own is used when it is not.
  url:
    process.env.NEXT_PUBLIC_SITE_URL ??
    (process.env.VERCEL_PROJECT_PRODUCTION_URL
      ? `https://${process.env.VERCEL_PROJECT_PRODUCTION_URL}`
      : "http://localhost:3000"),
};
