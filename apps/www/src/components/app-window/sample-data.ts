/** Made-up content of the app window: no real person, project or repository. */
export const user = { name: "John Doe", initials: "J" };

/** The hues are as far apart as those of the app. */
const acmeStore = { name: "acme-store", initials: "AS", hue: 137.5 };
const weatherCli = { name: "weather-cli", initials: "WC", hue: 275 };
const docsSite = { name: "docs-site", initials: "DS", hue: 52.5 };
const mobileApp = { name: "mobile-app", initials: "MA", hue: 190 };

export type Agent = "claude" | "codex" | "antigravity" | "opencode";

export type Session = {
  project: typeof acmeStore;
  title: string;
  branch: string;
  agent: Agent;
  ago: string;
  /** What other agents are doing for it. */
  tasks?: { title: string; agent: Agent }[];
};

export const project = acmeStore;
/** The open one. */
export const session: Session = {
  project,
  title: "Add coupon codes",
  branch: "feat/12-coupon-codes",
  agent: "claude",
  ago: "2m",
};

/** Another one, which needs the user. */
const waitingSession: Session = {
  project,
  title: "Fix cart rounding",
  branch: "fix/15-cart-rounding",
  agent: "codex",
  ago: "4m",
};

const forecast: Session = {
  project: weatherCli,
  title: "Cache the forecast",
  branch: "main",
  agent: "claude",
  ago: "9m",
  tasks: [
    { title: "Write the cache tests", agent: "codex" },
    { title: "Document the cache option", agent: "claude" },
  ],
};

export type SessionLists = {
  waiting: Session[];
  working: Session[];
  /** The ones listed; none while the state is folded. */
  done: Session[];
};

/** The sessions of the sidebar by state. */
export const sessionLists: SessionLists = {
  waiting: [waitingSession],
  working: [session, forecast],
  done: [],
};

/** The same on a busier day, for the window with room for them. */
export const busyLists: SessionLists = {
  waiting: [
    waitingSession,
    {
      project: docsSite,
      title: "Rewrite the quick start",
      branch: "docs/8-quick-start",
      agent: "opencode",
      ago: "6m",
    },
  ],
  working: [
    {
      ...session,
      tasks: [
        { title: "Write the tests for expired codes", agent: "codex" },
        { title: "Document the coupon API", agent: "claude" },
      ],
    },
    {
      project,
      title: "Speed up product search",
      branch: "perf/18-product-search",
      agent: "antigravity",
      ago: "7m",
    },
    { ...forecast, tasks: forecast.tasks?.slice(0, 1) },
    {
      project: mobileApp,
      title: "Sign in without a connection",
      branch: "feat/31-offline-sign-in",
      agent: "claude",
      ago: "12m",
    },
  ],
  done: [
    {
      project,
      title: "Retry failed payments",
      branch: "fix/9-payment-retry",
      agent: "claude",
      ago: "1h",
    },
  ],
};
export const doneCount = 12;

export const subagents = [
  { name: "Find the checkout code", elapsed: "0:18" },
  { name: "Write the coupon tests", elapsed: "0:11" },
];

export const changes = [
  { path: "src/checkout/coupon.ts", letter: "A", added: 24, removed: 0 },
  { path: "src/checkout/total.ts", letter: "M", added: 9, removed: 3 },
  { path: "tests/coupon.test.ts", letter: "A", added: 31, removed: 0 },
];

/** The rest of what the busier conversation changed. */
export const moreChanges = [
  { path: "src/checkout/redeem.ts", letter: "A", added: 38, removed: 0 },
  { path: "src/db/schema.ts", letter: "M", added: 7, removed: 1 },
];

/** How much of its weekly limit each account has used. OpenCode does not report it. */
export const limits: { agent: Agent; used: number }[] = [
  { agent: "claude", used: 42 },
  { agent: "codex", used: 18 },
  { agent: "antigravity", used: 27 },
];

/** Part of the change to `total.ts`, numbered as in the file it leaves, or as before if removed. */
export const diff: {
  path: string;
  lines: { kind: " " | "+" | "-"; number: number; code: string }[];
} = {
  path: "src/checkout/total.ts",
  lines: [
    { kind: " ", number: 8, code: "export function total(cart: Cart, code?: string) {" },
    { kind: "-", number: 9, code: "  return subtotal(cart) + shipping(cart);" },
    { kind: "+", number: 9, code: "  const coupon = code ? findCoupon(code) : null;" },
    { kind: "+", number: 10, code: "  const discount = coupon?.amount ?? 0;" },
    { kind: "+", number: 11, code: "  return subtotal(cart) - discount + shipping(cart);" },
    { kind: " ", number: 12, code: "}" },
    { kind: " ", number: 13, code: "" },
    { kind: " ", number: 14, code: "export function summary(cart: Cart, code?: string) {" },
    { kind: "-", number: 13, code: "  const amount = total(cart);" },
    { kind: "-", number: 14, code: "  return { amount };" },
    { kind: "+", number: 15, code: "  const coupon = code ? findCoupon(code) : null;" },
    { kind: "+", number: 16, code: "  const amount = total(cart, code);" },
    { kind: "+", number: 17, code: "  return {" },
    { kind: "+", number: 18, code: "    amount," },
    { kind: "+", number: 19, code: "    coupon: coupon?.code," },
    { kind: "+", number: 20, code: "  };" },
    { kind: " ", number: 21, code: "}" },
  ],
};

/** The comments on `diff`, each under an added line: the user's and one that Codex left. */
export const comments = [
  {
    line: 11,
    author: null,
    body: "A coupon larger than the cart makes this negative. Never go below zero.",
  },
  {
    line: 16,
    author: "Codex",
    body: "The coupon is looked up twice, here and in total(). Pass it instead of its code.",
  },
];

/** Tokens by day for a month, in hundreds of thousands: what each agent spent. */
export const use: ({ day: number } & Record<Agent, number>)[] = [
  [21, 6, 4, 0],
  [34, 11, 7, 3],
  [28, 14, 0, 5],
  [9, 0, 0, 0],
  [4, 3, 2, 0],
  [31, 12, 9, 4],
  [42, 17, 12, 6],
  [38, 9, 6, 8],
  [45, 21, 15, 3],
  [26, 15, 8, 5],
  [7, 2, 0, 2],
  [0, 0, 0, 0],
  [36, 19, 11, 7],
  [48, 14, 14, 4],
  [33, 22, 9, 9],
  [51, 18, 16, 6],
  [29, 24, 7, 8],
  [12, 4, 3, 0],
  [6, 0, 0, 3],
  [40, 16, 13, 5],
  [37, 27, 10, 11],
  [55, 20, 12, 7],
  [44, 31, 17, 9],
  [39, 12, 6, 4],
  [14, 8, 2, 0],
  [3, 5, 0, 2],
  [47, 23, 14, 8],
  [58, 29, 15, 10],
  [41, 34, 12, 13],
  [35, 18, 9, 6],
].map(([claude = 0, codex = 0, antigravity = 0, opencode = 0], day) => ({
  day,
  claude,
  codex,
  antigravity,
  opencode,
}));

/** What the statistics page says besides the use by day. */
export const statistics = {
  year: "1,284 turns in the last year",
  streak: "18 days in a row",
  figures: [
    { label: "Turns", value: "312" },
    { label: "Input from cache", value: "87%" },
    { label: "Cost", value: "$64.18" },
    { label: "Time worked", value: "21 hr 40 min" },
  ],
  /** The days named under the chart, evenly apart. */
  days: ["Nov 2", "Nov 9", "Nov 16", "Nov 23", "Nov 30"],
};
