// A file path in one line, shortened in the middle: the start gives way (with an ellipsis) and the last two segments stay. The full path is its title.
// Copy and Show in Finder/Explorer are actions the parent gives, so a test gives fakes.
import { Show, createSignal, onCleanup } from 'solid-js';
import { fileManagerName, type FileManagerPlatform as Platform } from './file-manager-name.ts';
import './settings.css';
import './PathText.css';

/** The text to the left of the last two segments, and those segments. A short path is all tail. */
export function splitPath(path: string): { head: string; tail: string } {
  const separator = path.includes('\\') && !path.includes('/') ? '\\' : '/';
  const parts = path.split(separator);
  if (parts.length <= 3) return { head: '', tail: path };
  const tail = separator + parts.slice(-2).join(separator);
  return { head: parts.slice(0, -2).join(separator), tail };
}

/** The clipboard, for a click; a blocked clipboard changes nothing. */
export async function copyToClipboard(text: string): Promise<void> {
  await navigator.clipboard?.writeText(text);
}

export interface PathTextProps {
  path: string;
  /** Copies the path; the clipboard when omitted. */
  copy?(path: string): void | Promise<void>;
  /** Shows the path in the file manager; no button when omitted. */
  reveal?(path: string): void | Promise<void>;
  platform?: Platform;
  testId?: string;
}

export default function PathText(props: PathTextProps) {
  const [copied, setCopied] = createSignal(false);
  const [revealFailed, setRevealFailed] = createSignal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  const parts = () => splitPath(props.path);
  async function reveal() {
    try {
      await props.reveal!(props.path);
      setRevealFailed(false);
    } catch {
      setRevealFailed(true);
    }
  }
  async function copy() {
    try {
      await (props.copy ?? copyToClipboard)(props.path);
      setCopied(true);
      clearTimeout(timer);
      timer = setTimeout(() => setCopied(false), 1500);
    } catch {
      /* the clipboard may be blocked; the path stays on screen */
    }
  }
  return (
    <div class="path-text">
      <span class="path-name" title={props.path} data-testid={props.testId}>
        <Show when={parts().head}>
          <span class="path-head">{parts().head}</span>
        </Show>
        <span class="path-tail">{parts().tail}</span>
      </span>
      <span class="path-actions">
        <button type="button" class="path-act" aria-label={`Copy ${props.path}`} onClick={() => void copy()}>
          {copied() ? 'Copied' : 'Copy'}
        </button>
        <Show when={props.reveal}>
          <button
            type="button"
            class="path-act"
            aria-label={`Show ${props.path} in ${fileManagerName(props.platform ?? 'linux')}`}
            onClick={() => void reveal()}
          >
            {revealFailed() ? 'Not found' : `Show in ${fileManagerName(props.platform ?? 'linux')}`}
          </button>
        </Show>
      </span>
    </div>
  );
}
