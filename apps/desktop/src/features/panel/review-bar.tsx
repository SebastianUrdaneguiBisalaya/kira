import { SendIcon } from "lucide-react";
import { useCallback, useState } from "react";

import type { SessionId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { DiscardButton } from "./discard-button";
import { sendReview } from "./review-message";
import { isReady, isUndecided, useReview } from "./review-store";

/** How many comments wait to be sent or chosen, and the buttons for all of them. Hidden without any. */
export function ReviewBar({ session }: { session: SessionId }) {
  const t = useText();
  const count = useReview((state) => state.comments[session]?.filter(isReady).length ?? 0);
  const undecided = useReview((state) => state.comments[session]?.filter(isUndecided).length ?? 0);
  const choose = useReview((state) => state.choose);
  const sending = useReview((state) => state.sending !== null);
  const remove = useReview((state) => state.remove);
  const [failed, setFailed] = useState(false);

  const send = useCallback(async () => {
    setFailed(false);
    try {
      await sendReview(session);
    } catch (error) {
      console.error(error);
      setFailed(true);
    }
  }, [session]);
  const discard = useCallback(() => {
    // Those being written are not counted here, so they stay.
    const saved =
      useReview.getState().comments[session]?.filter((comment) => comment.draft === null) ?? [];
    remove(session, new Set(saved.map((comment) => comment.id)));
  }, [session, remove]);
  const chooseAll = useCallback(() => {
    const found = useReview.getState().comments[session]?.filter(isUndecided) ?? [];
    choose(session, new Set(found.map((comment) => comment.id)), true);
  }, [session, choose]);

  if (count + undecided === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1">
      {undecided > 0 && (
        <div className="flex items-center gap-2">
          <span className="min-w-0 flex-1 truncate text-xs text-muted-foreground">
            {t("review.undecided", { count: undecided })}
          </span>
          <Button variant="ghost" size="sm" onClick={chooseAll}>
            {t("review.chooseAll")}
          </Button>
        </div>
      )}
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1 truncate text-xs text-muted-foreground">
          {t("review.pending", { count })}
        </span>
        <DiscardButton all onDiscard={discard} />
        <Button size="sm" disabled={sending || count === 0} onClick={() => void send()}>
          <SendIcon />
          {t("review.send")}
        </Button>
      </div>
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {t("review.failed")}
        </p>
      )}
    </div>
  );
}
