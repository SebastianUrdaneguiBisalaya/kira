import { KiraMark } from "#components/kira-logo";

import { useText } from "../preferences/store";
import { useFirstName } from "./use-first-name";

/** What the page shows before a session is open: a greeting by first name and the question of the day. */
export function EmptyState() {
  const t = useText();
  const name = useFirstName();
  return (
    <div className="flex h-full flex-col items-center justify-center gap-1 px-4 text-center">
      <KiraMark className="mb-6 h-20 mask-b-from-10% mask-b-to-100% text-foreground/20" />
      <h2 className="font-heading text-2xl font-semibold">
        {name ? t("chat.empty.greeting", { name }) : t("chat.empty.greetingAnonymous")}
      </h2>
      <p className="text-muted-foreground">{t("chat.empty.question")}</p>
    </div>
  );
}
