import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import type { ITheme } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";

import { terminals } from "@kira/ipc";

import "@xterm/xterm/css/xterm.css";

/** How long without output before the command that was running counts as over. */
const QUIET_DELAY = 500;

/**
 * Turns a CSS color, such as the theme's `oklch`, into one the terminal can read. The browser
 * paints it on a pixel and the pixel is read back.
 */
function resolveColor(css: string) {
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) {
    return css;
  }
  context.fillStyle = css;
  context.fillRect(0, 0, 1, 1);
  const [red = 0, green = 0, blue = 0, alpha = 255] = context.getImageData(0, 0, 1, 1).data;
  return `rgba(${red}, ${green}, ${blue}, ${alpha / 255})`;
}

/** The terminal's colors, from the theme tokens of the page. */
function themeFromPage(): ITheme {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => resolveColor(style.getPropertyValue(name).trim());
  return {
    background: token("--background"),
    foreground: token("--foreground"),
    cursor: token("--foreground"),
    selectionBackground: token("--muted"),
  };
}

/**
 * One terminal: the user's shell in `dir`, drawn by xterm. It lives while its tab does, even when
 * another session is shown. Closing the tab ends the shell and its processes.
 */
export function TerminalView({
  dir,
  visible,
  onTitle,
  onQuiet,
  onExit,
}: {
  dir: string;
  /** Hidden terminals keep running; they are only not measured. */
  visible: boolean;
  onTitle: (title: string) => void;
  /** The output paused, so a command may have finished. */
  onQuiet: () => void;
  /** The shell ended, for instance with `exit`. */
  onExit: () => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const fit = useRef<FitAddon | null>(null);
  // Read when the title changes, so a new callback never restarts the shell.
  const title = useRef(onTitle);
  useEffect(() => {
    title.current = onTitle;
  }, [onTitle]);
  const quiet = useRef(onQuiet);
  useEffect(() => {
    quiet.current = onQuiet;
  }, [onQuiet]);
  const exited = useRef(onExit);
  useEffect(() => {
    exited.current = onExit;
  }, [onExit]);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return undefined;
    }
    const term = new Terminal({
      cursorBlink: true,
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue("--font-mono"),
      fontSize: 12,
      theme: themeFromPage(),
    });
    const fitter = new FitAddon();
    term.loadAddon(fitter);
    term.open(element);
    fit.current = fitter;

    let id: number | null = null;
    let closed = false;
    let settling: ReturnType<typeof setTimeout> | undefined;
    terminals
      .open(
        dir,
        { rows: term.rows, cols: term.cols },
        (bytes) => {
          term.write(bytes);
          clearTimeout(settling);
          settling = setTimeout(() => quiet.current(), QUIET_DELAY);
        },
        // Closing a terminal from here also ends its shell: only an exit nobody asked for counts.
        () => {
          if (!closed) {
            exited.current();
          }
        },
      )
      .then(
        (opened) => {
          if (closed) {
            // The tab went away while the shell was starting.
            terminals.close(opened).catch((error: unknown) => console.error(error));
            return undefined;
          }
          id = opened;
          // The terminal may have been resized while the shell started.
          return terminals.resize(opened, { rows: term.rows, cols: term.cols });
        },
        (error: unknown) => {
          console.error(error);
          setFailed((error as { message?: string } | null)?.message ?? "");
        },
      )
      .catch((error: unknown) => console.error(error));

    const data = term.onData((input) => {
      if (id !== null) {
        terminals.write(id, input).catch((error: unknown) => console.error(error));
      }
    });
    const resized = term.onResize(({ rows, cols }) => {
      if (id !== null) {
        terminals.resize(id, { rows, cols }).catch((error: unknown) => console.error(error));
      }
    });
    const titled = term.onTitleChange((value) => title.current(value));

    // A hidden terminal measures zero: it is fitted when it is shown again.
    const observer = new ResizeObserver(() => {
      if (element.offsetWidth > 0 && element.offsetHeight > 0) {
        fitter.fit();
      }
    });
    observer.observe(element);
    // The theme changes with light and dark, and with the chosen color.
    const theme = new MutationObserver(() => {
      term.options.theme = themeFromPage();
    });
    theme.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class", "data-tint", "style"],
    });

    return () => {
      closed = true;
      clearTimeout(settling);
      observer.disconnect();
      theme.disconnect();
      data.dispose();
      resized.dispose();
      titled.dispose();
      if (id !== null) {
        terminals.close(id).catch((error: unknown) => console.error(error));
      }
      term.dispose();
      fit.current = null;
    };
  }, [dir]);

  // Shown again: measure, because the size may have changed while it was hidden.
  useEffect(() => {
    if (visible) {
      fit.current?.fit();
    }
  }, [visible]);

  return (
    <div className="flex size-full flex-col">
      {failed !== null && (
        <p role="alert" className="p-2 text-xs text-destructive">
          {failed}
        </p>
      )}
      <div ref={host} className="min-h-0 flex-1 px-2 pt-1" />
    </div>
  );
}
