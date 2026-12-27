/** Numbers and dates of the statistics, written in the language of the interface. */
import { useMemo } from "react";

import type { Usage } from "@kira/ipc";

import { usePreferences } from "../preferences/store";

const MINUTE = 60_000;

/** Everything a turn read and wrote, also what came from the cache. */
export const tokensOf = (usage: Usage) =>
  usage.inputTokens + usage.cachedInputTokens + usage.outputTokens;

/** A day of the week, 0 for Sunday, as a date: the first day of 2023 was one. */
const inWeek = (index: number) => new Date(2023, 0, 1 + index);

/** A period's start in local time. A date without a time would be read as UTC. */
const local = (start: string) => new Date(start.includes("T") ? start : `${start}T00:00`);

function formatsOf(locale: string) {
  const number = new Intl.NumberFormat(locale);
  const compact = new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 });
  const percent = new Intl.NumberFormat(locale, { style: "percent" });
  const cost = new Intl.NumberFormat(locale, {
    style: "currency",
    currency: "USD",
    currencyDisplay: "narrowSymbol",
  });
  const unit = (name: "hour" | "minute") =>
    new Intl.NumberFormat(locale, { style: "unit", unit: name, unitDisplay: "short" });
  const hours = unit("hour");
  const minutes = unit("minute");
  const hour = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" });
  const day = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" });
  const date = new Intl.DateTimeFormat(locale, {
    weekday: "long",
    day: "numeric",
    month: "short",
    year: "numeric",
  });
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "long" });
  const shortWeekday = new Intl.DateTimeFormat(locale, { weekday: "short" });
  return {
    number: (value: number) => number.format(value),
    compact: (value: number) => compact.format(value),
    percent: (value: number) => percent.format(value),
    cost: (value: number) => cost.format(value),
    duration: (ms: number) => {
      const total = Math.round(ms / MINUTE);
      const whole = Math.floor(total / 60);
      const rest = minutes.format(total % 60);
      return whole > 0 ? `${hours.format(whole)} ${rest}` : rest;
    },
    /** A period in an axis: its hour, or its day. */
    period: (start: string) => (start.includes("T") ? hour : day).format(local(start)),
    date: (start: string) => date.format(local(start)),
    hour: (index: number) => hour.format(new Date(2023, 0, 1, index)),
    weekday: (index: number) => weekday.format(inWeek(index)),
    shortWeekday: (index: number) => shortWeekday.format(inWeek(index)),
  };
}

export type Formats = ReturnType<typeof formatsOf>;

/** The formats of the current language. They only change with it. */
export function useFormats() {
  const locale = usePreferences((state) => state.locale);
  return useMemo(() => formatsOf(locale), [locale]);
}
