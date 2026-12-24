import { useEffect } from "react";

import { DiffArea } from "../panel/diff-area";
import { useSelectedSession } from "../sessions/navigation";
import { Composer } from "./composer";
import { EmptyState } from "./empty-state";
import { SessionHeader } from "./session-header";
import { useChat } from "./store";
import { Timeline } from "./timeline";

/** The main area: the open session's conversation, or a greeting, and the message box underneath. */
export function ChatPage() {
  const selected = useSelectedSession();
  const chat = useChat((state) => (selected ? state.chats[selected] : undefined));
  const open = useChat((state) => state.open);
  const prune = useChat((state) => state.prune);

  // Also runs again when the chat was dropped, because events were lost.
  useEffect(() => {
    if (selected && !chat) {
      open(selected).catch((error: unknown) => console.error(error));
    }
  }, [selected, chat, open]);

  useEffect(() => {
    prune(selected);
  }, [selected, prune]);

  return (
    <DiffArea>
      <div className="flex h-full min-h-0 flex-col">
        <SessionHeader />
        <div className="min-h-0 flex-1">
          {selected && chat ? (
            <Timeline id={selected} chat={chat} />
          ) : selected ? null : (
            <EmptyState />
          )}
        </div>
        <Composer session={selected} />
      </div>
    </DiffArea>
  );
}
