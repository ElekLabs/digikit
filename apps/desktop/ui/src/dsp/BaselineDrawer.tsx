import { Show } from 'solid-js';
import FailureDetail from '@digi/workbench-core/ui/dsp-report/FailureDetail.tsx';
import '@digi/workbench-core/ui/dsp-report/report.css';
import type { BaselineRuns } from './baseline-runs';
import { blobSound } from './blob-sound';

/** The open failure, in the dock. */
export default function BaselineDrawer(props: { runs: BaselineRuns }) {
  return (
    <div class="dr-report dsp-baseline-drawer">
      <Show when={props.runs.selected()} keyed fallback={<p>Select a failure in the DSP tab.</p>}>
        {(open) => <FailureDetail report={open.report} outcome={open.outcome} sound={blobSound()} />}
      </Show>
    </div>
  );
}
