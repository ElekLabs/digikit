import { Show, createEffect, createSignal, type JSX } from 'solid-js';
import { Button } from '@digi/module-ui/ui';

/**
 * "Record from target" in a modal dialog. The content is made at the first opening and stays when the dialog closes: a
 * recording that runs goes on.
 */
export default function RecordDialog(props: { open: boolean; close(): void; children: JSX.Element }) {
  let dialog!: HTMLDialogElement;
  const [used, setUsed] = createSignal(false);
  createEffect(() => {
    if (props.open) {
      setUsed(true);
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) dialog.close();
  });
  return (
    <dialog ref={dialog} class="dsp-record" aria-labelledby="dsp-record-title" onClose={() => props.close()}>
      <header>
        <h3 id="dsp-record-title">Record from target</h3>
        <Button onClick={() => props.close()}>Close</Button>
      </header>
      <Show when={used()}>{props.children}</Show>
    </dialog>
  );
}
