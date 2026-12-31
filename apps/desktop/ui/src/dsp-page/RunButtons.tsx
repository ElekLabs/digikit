import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { jobOf, type BaselineRun } from './baseline/baseline-run';

/** Run (quick) and Run full; while a job goes on, Run is Cancel. */
export default function RunButtons(props: { run: BaselineRun; module: string; blocked: boolean }) {
  const job = () => jobOf(props.run.state());
  return (
    <>
      <Show
        when={job()}
        fallback={
          <Button
            class="dsp-run-button"
            variant="primary"
            disabled={props.blocked}
            onClick={() => void props.run.start(props.module, true)}
          >
            Run
          </Button>
        }
      >
        {(held) => (
          <Button
            class="dsp-run-button"
            variant="primary"
            disabled={held().phase === 'cancelling'}
            onClick={() => void props.run.cancel()}
          >
            {held().phase === 'cancelling' ? 'Cancelling…' : 'Cancel'}
          </Button>
        )}
      </Show>
      <Button disabled={props.blocked || !!job()} onClick={() => void props.run.start(props.module, false)}>
        Run full
      </Button>
    </>
  );
}
