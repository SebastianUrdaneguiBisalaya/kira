import { memo } from "react";
import type { ComponentProps, ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

import { useHighlightedCode } from "#hooks/use-highlighted-code";
import { links } from "@kira/ipc";
import {
  CodeBlock,
  CodeBlockActions,
  CodeBlockContent,
  CodeBlockCopyButton,
  CodeBlockHeader,
  CodeBlockLine,
  CodeBlockTitle,
} from "@kira/ui/components/code-block";

import { useText } from "../features/preferences/store";

/** A fenced block of code, highlighted as it streams. */
function Code({ code, language }: { code: string; language: string }) {
  const lines = useHighlightedCode(code, language);
  return (
    <CodeBlock size="sm" className="my-2">
      <CodeBlockHeader>
        <CodeBlockTitle>{language}</CodeBlockTitle>
        <CodeBlockActions>
          <CodeBlockCopyButton value={code} />
        </CodeBlockActions>
      </CodeBlockHeader>
      <CodeBlockContent>
        {lines.map((line, index) => (
          // Lines only ever grow at the end while streaming, so their position is their identity.
          // oxlint-disable-next-line react/no-array-index-key
          <CodeBlockLine key={index}>{line}</CodeBlockLine>
        ))}
      </CodeBlockContent>
    </CodeBlock>
  );
}

const isMac = navigator.platform.toLowerCase().includes("mac");

/**
 * A link of the agent's text. A plain click does nothing, so the page is never left by accident;
 * `⌘` click on macOS and `Ctrl` click elsewhere open it in the system browser.
 */
function Link({ href, children }: { href?: string; children?: ReactNode }) {
  const t = useText();
  return (
    <a
      href={href}
      title={t("chat.link.open", { key: isMac ? "⌘" : "Ctrl" })}
      className="underline underline-offset-2"
      onClick={(event) => {
        event.preventDefault();
        if (href && (isMac ? event.metaKey : event.ctrlKey)) {
          links.open(href).catch((error: unknown) => console.error(error));
        }
      }}
    >
      {children}
    </a>
  );
}

const components: ComponentProps<typeof ReactMarkdown>["components"] = {
  // Block code arrives as `<pre><code class="language-x">`; the block is drawn from `code`.
  pre: ({ children }) => <>{children}</>,
  code: ({ className, children }) => {
    const language = /language-(\S+)/.exec(className ?? "")?.[1];
    const text = String(children);
    if (language || text.includes("\n")) {
      return <Code code={text} language={language ?? "text"} />;
    }
    return <code className="rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]">{children}</code>;
  },
  p: ({ children }) => <p className="my-2 first:mt-0 last:mb-0">{children}</p>,
  ul: ({ children }) => <ul className="my-2 list-disc ps-5">{children}</ul>,
  ol: ({ children }) => <ol className="my-2 list-decimal ps-5">{children}</ol>,
  li: ({ children }) => <li className="my-0.5">{children}</li>,
  h1: ({ children }) => (
    <h3 className="mt-4 mb-2 font-heading text-base font-semibold">{children}</h3>
  ),
  h2: ({ children }) => (
    <h3 className="mt-4 mb-2 font-heading text-base font-semibold">{children}</h3>
  ),
  h3: ({ children }) => <h4 className="mt-3 mb-1.5 font-heading font-semibold">{children}</h4>,
  h4: ({ children }) => <h4 className="mt-3 mb-1.5 font-heading font-semibold">{children}</h4>,
  blockquote: ({ children }) => (
    <blockquote className="my-2 border-s-2 ps-3 text-muted-foreground">{children}</blockquote>
  ),
  a: Link,
  table: ({ children }) => (
    <div className="my-2 [scrollbar-gutter:stable] overflow-auto">
      <table className="w-full border-collapse text-left">{children}</table>
    </div>
  ),
  th: ({ children }) => <th className="border-b px-2 py-1 font-medium">{children}</th>,
  td: ({ children }) => <td className="border-b px-2 py-1">{children}</td>,
  hr: () => <hr className="my-3" />,
};

const plugins = [remarkGfm];

/** Markdown from the agent. Memoized: a row only renders again when its own text changes. */
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  return (
    <div className="min-w-0 leading-relaxed">
      <ReactMarkdown remarkPlugins={plugins} components={components}>
        {text}
      </ReactMarkdown>
    </div>
  );
});
