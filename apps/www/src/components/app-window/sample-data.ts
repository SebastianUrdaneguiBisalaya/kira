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

/** The weekly limit of each agent's account. */
export const limits = { claude: 42, codex: 18 };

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

/** Tokens by day for a month, in hundreds of thousands: what Claude spent and what Codex did. */
export const use: { day: number; claude: number; codex: number }[] = [
  [21, 6],
  [34, 11],
  [28, 14],
  [9, 0],
  [4, 3],
  [31, 12],
  [42, 17],
  [38, 9],
  [45, 21],
  [26, 15],
  [7, 2],
  [0, 0],
  [36, 19],
  [48, 14],
  [33, 22],
  [51, 18],
  [29, 24],
  [12, 4],
  [6, 0],
  [40, 16],
  [37, 27],
  [55, 20],
  [44, 31],
  [39, 12],
  [14, 8],
  [3, 5],
  [47, 23],
  [58, 29],
  [41, 34],
  [35, 18],
].map(([claude = 0, codex = 0], day) => ({ day, claude, codex }));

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
