import { WrenchIcon } from "lucide-react";
import { useCallback, useEffect, useId, useMemo, useState } from "react";

import { github } from "@kira/ipc";
import type { Feedback, GitHubTarget, SessionId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@kira/ui/components/dialog";

import { sendMessage } from "../../chat/send";
import { useText } from "../../preferences/store";
import { itemsOf, messageOf } from "./feedback";
import type { FeedbackItem } from "./feedback";

const groups = ["failures", "threads", "comments"] as const;

function ItemRow({
  item,
  checked,
  onChange,
}: {
  item: FeedbackItem;
  checked: boolean;
  onChange: (id: string, checked: boolean) => void;
}) {
  const id = useId();
  return (
    <li className="flex items-start gap-2 rounded-md border p-2">
      <Checkbox
        id={id}
        className="mt-0.5"
        checked={checked}
        onCheckedChange={(next) => onChange(item.id, next)}
      />
      <label htmlFor={id} className="min-w-0 flex-1 text-xs">
        <span className="block font-medium break-words">{item.title}</span>
        {item.summary !== "" && (
          <span className="line-clamp-3 break-words text-muted-foreground">{item.summary}</span>
        )}
      </label>
    </li>
  );
}

/** Reads the feedback when it is shown, so it is never an old one. */
function Body({
  session,
  target,
  number,
  onDone,
}: {
  session: SessionId;
  target: GitHubTarget;
  number: number;
  onDone: () => void;
}) {
  const t = useText();
  const [feedback, setFeedback] = useState<Feedback | null>(null);
  // What the user changed; the rest is as suggested.
  const [changed, setChanged] = useState<ReadonlyMap<string, boolean>>(new Map());
  const [failed, setFailed] = useState<"read" | "send" | null>(null);
  const [sending, setSending] = useState(false);

  useEffect(() => {
    let current = true;
    github.feedback(target, number).then(
      (found) => current && setFeedback(found),
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed("read");
        }
      },
    );
    return () => {
      current = false;
    };
  }, [target, number]);

  const items = useMemo(() => (feedback ? itemsOf(feedback) : []), [feedback]);
  const chosen = useMemo(
    () => items.filter((item) => changed.get(item.id) ?? item.suggested),
    [items, changed],
  );
  const change = useCallback(
    (id: string, checked: boolean) => setChanged((others) => new Map(others).set(id, checked)),
    [],
  );
  const send = useCallback(async () => {
    setSending(true);
    setFailed(null);
    try {
      // The session exists, so there is nothing to create or open.
      await sendMessage(session, messageOf(number, chosen), [], null, () => {});
      onDone();
    } catch (error) {
      console.error(error);
      setFailed("send");
      setSending(false);
    }
  }, [session, number, chosen, onDone]);

  return (
    <DialogContent className="flex max-h-[min(44rem,90vh)] flex-col sm:max-w-2xl">
      <DialogHeader>
        <DialogTitle>{t("panel.pr.fix")}</DialogTitle>
        <DialogDescription>{t("panel.pr.fix.description")}</DialogDescription>
      </DialogHeader>
      <div className="flex min-h-0 flex-1 [scrollbar-gutter:stable] flex-col gap-4 overflow-auto">
        {feedback === null && failed === null && (
          <p className="text-xs text-muted-foreground">{t("panel.pr.fix.loading")}</p>
        )}
        {feedback !== null && items.length === 0 && (
          <p className="text-xs text-muted-foreground">{t("panel.pr.fix.empty")}</p>
        )}
        {groups.map((group) => {
          const own = items.filter((item) => item.group === group);
          return own.length === 0 ? null : (
            <section key={group} className="flex flex-col gap-2">
              <h3 className="text-xs font-medium text-muted-foreground">
                {t(`panel.pr.fix.${group}`)}
              </h3>
              <ul className="flex flex-col gap-2">
                {own.map((item) => (
                  <ItemRow
                    key={item.id}
                    item={item}
                    checked={changed.get(item.id) ?? item.suggested}
                    onChange={change}
                  />
                ))}
              </ul>
            </section>
          );
        })}
        {feedback?.truncated && (
          <p className="text-xs text-warning">{t("panel.pr.fix.truncated")}</p>
        )}
      </div>
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {t(failed === "read" ? "panel.pr.fix.unreadable" : "panel.pr.fix.failed")}
        </p>
      )}
      <DialogFooter>
        <Button disabled={sending || chosen.length === 0} onClick={() => void send()}>
          {t("review.send")}
        </Button>
      </DialogFooter>
    </DialogContent>
  );
}

/** Sends the failed checks and the comments of a pull request that the user chooses to the agent. */
export function FixDialog({
  session,
  target,
  number,
}: {
  session: SessionId;
  target: GitHubTarget;
  number: number;
}) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant="outline" size="sm" />}>
        <WrenchIcon />
        {t("panel.pr.fix")}
      </DialogTrigger>
      {open && <Body session={session} target={target} number={number} onDone={close} />}
    </Dialog>
  );
}
