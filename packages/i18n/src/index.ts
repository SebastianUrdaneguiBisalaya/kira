/** Every text Kira shows, in each language it speaks. */
import { en } from "./en";
import { es } from "./es";
import type { MessageKey, Messages } from "./messages";

export type { MessageKey };

const messages = { en, es } satisfies Record<string, Messages>;

export type Locale = keyof typeof messages;

/** Each language named in itself, so its speakers can find it. */
export const localeNames: Record<Locale, string> = { en: "English", es: "Español" };

export const locales: Locale[] = ["en", "es"];

/** The first supported language among the user's, or English. */
export function detectLocale(preferred: readonly string[]): Locale {
  for (const tag of preferred) {
    const language = tag.split("-")[0];
    const found = locales.find((locale) => locale === language);
    if (found) {
      return found;
    }
  }
  return "en";
}

/** A text, with each `{name}` replaced by `values.name`. */
export function translate(
  locale: Locale,
  key: MessageKey,
  values: Record<string, string | number> = {},
): string {
  return messages[locale][key].replace(/\{(\w+)\}/g, (placeholder, name: string) =>
    String(values[name] ?? placeholder),
  );
}
