import { ProviderIcon } from "#components/provider-icon";
import type { ProviderId } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";
import { useAgentName } from "./agent-name";

/*!
 * The style of the pill is adapted from `ContextChip` of T3 Code (https://github.com/pingdotgg/t3code).
 *
 * MIT License
 *
 * Copyright (c) 2026 T3 Tools Inc.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE.
 */

/** An agent named inside a text, with its icon, sized by the text around it. */
export function AgentPill({ agent, selected = false }: { agent: ProviderId; selected?: boolean }) {
  const t = useText();
  const name = useAgentName(agent);
  return (
    <Badge
      variant="outline"
      className={`h-auto max-w-full gap-[0.3em] bg-background px-[0.5em] py-0 align-baseline text-[0.92em] leading-[normal] [&>svg]:size-[1em]! ${
        selected ? "border-ring ring-2 ring-ring/50" : ""
      }`}
    >
      <ProviderIcon provider={agent} className="shrink-0" />
      <span className="sr-only select-none">{t("chat.mention.agent")} </span>
      <span className="min-w-0 self-baseline truncate">{name}</span>
    </Badge>
  );
}
