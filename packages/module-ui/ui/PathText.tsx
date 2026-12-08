// A file path in one line, shortened in the middle: the start gives way (with an ellipsis) and the last two segments stay. The full path is its title.
// Copy and Show in the file manager are actions the parent gives, so a test gives fakes.
import { Show, createSignal, onCleanup } from 'solid-js';
import { splitPath } from './split-path.ts';
import './tokens.css';
import './PathText.css';

export interface PathTextProps {
  path: string;
  /** Copies the path. */
  copy(path: string): void | Promise<void>;
  /** Shows the path in the file manager; no button when omitted. */
  reveal?(path: string): void | Promise<void>;
  /** What the platform calls its file manager, for "Show in …". */
  fileManager?: string;
  testId?: string;
}

export default function PathText(props: PathTextProps) {
  const [copied, setCopied] = createSignal(false);
  const [revealFailed, setRevealFailed] = createSignal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  const parts = () => splitPath(props.path);
  const fileManager = () => props.fileManager ?? 'File Manager';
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
      await props.copy(props.path);
      setCopied(true);
      clearTimeout(timer);
      timer = setTimeout(() => setCopied(false), 1500);
    } catch {
      /* the clipboard may be blocked; the path stays on screen */
    }
  }
  return (
    <div class="dku-path-text">
      <span class="dku-path-name" title={props.path} data-testid={props.testId}>
        <Show when={parts().head}>
          <span class="dku-path-head">{parts().head}</span>
        </Show>
        <span class="dku-path-tail">{parts().tail}</span>
      </span>
      <span class="dku-path-actions">
        <button type="button" class="dku-path-act" aria-label={`Copy ${props.path}`} onClick={() => void copy()}>
          {copied() ? 'Copied' : 'Copy'}
        </button>
        <Show when={props.reveal}>
          <button
            type="button"
            class="dku-path-act"
            aria-label={`Show ${props.path} in ${fileManager()}`}
            onClick={() => void reveal()}
          >
            {revealFailed() ? 'Not found' : `Show in ${fileManager()}`}
          </button>
        </Show>
      </span>
    </div>
  );
}
