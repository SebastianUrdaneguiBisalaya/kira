/** Made-up content of the app window: no real person, project or repository. */
export const user = { name: "John Doe", initials: "JD" };

export const projects = [
  {
    name: "acme-store",
    sessions: [
      { title: "Add coupon codes", branch: "feat/12-coupon-codes", state: "working", ago: "2m" },
      { title: "Fix cart rounding", branch: "fix/15-cart-rounding", state: "waiting", ago: "4m" },
      { title: "Show order history", branch: "feat/18-order-history", state: "working", ago: "9m" },
    ],
  },
  {
    name: "weather-cli",
    sessions: [{ title: "Cache the forecast", branch: "main", state: "done", ago: "1h" }],
  },
] as const;

export type SessionState = (typeof projects)[number]["sessions"][number]["state"];

export const project = projects[0];
export const session = project.sessions[0];

export const subagents = [
  { name: "Find the checkout code", elapsed: "0:18" },
  { name: "Write the coupon tests", elapsed: "0:11" },
];

export const changes = [
  { path: "src/checkout/coupon.ts", letter: "A", added: 24, removed: 0 },
  { path: "src/checkout/total.ts", letter: "M", added: 9, removed: 3 },
  { path: "tests/coupon.test.ts", letter: "A", added: 31, removed: 0 },
];

export const limits = [
  { window: "5h", percent: 42 },
  { window: "7d", percent: 18 },
];
