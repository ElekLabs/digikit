// A failure in one short sentence, with the raw detail behind a disclosure ("Details"). `tone="muted"` is for what is not a failure (an optional file).
import { Show } from 'solid-js';
import './tokens.css';
import './ErrorLine.css';

export interface ErrorLineProps {
  message: string;
  /** The raw text of the error; hidden until the user opens it. */
  detail?: string;
  tone?: 'error' | 'muted';
}

export default function ErrorLine(props: ErrorLineProps) {
  return (
    <div
      class="dku-error-line"
      classList={{ muted: props.tone === 'muted' }}
      role={props.tone === 'muted' ? undefined : 'alert'}
    >
      <Show when={props.detail} fallback={<span>{props.message}</span>}>
        <details>
          <summary>
            <span>{props.message}</span>
            <span class="dku-error-more">Details</span>
          </summary>
          <pre>{props.detail}</pre>
        </details>
      </Show>
    </div>
  );
}
