import { Show, onCleanup, untrack } from 'solid-js';
import FailureDetail from '@digi/workbench-core/ui/dsp-report/FailureDetail.tsx';
import { createSoundPlayer } from '@digi/workbench-core/ui/dsp-report/sound-player.ts';
import '@digi/workbench-core/ui/dsp-report/report.css';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import type { BaselineResults } from './baseline/baseline-results';
import { blobSound } from './blob-sound';

/** The open failure, in the dock. */
export default function FailureDrawer(props: { results: BaselineResults; speaker: Speaker }) {
  // the app's content policy refuses data media: a sound becomes a blob
  const player = createSoundPlayer(
    blobSound(),
    undefined,
    untrack(() => props.speaker),
  );
  onCleanup(player.stop);
  return (
    <div class="dr-report dsp-failure-drawer">
      <Show when={props.results.selected()} keyed fallback={<p>Select a failure on the DSP page.</p>}>
        {(open) => <FailureDetail report={open.report} outcome={open.outcome} player={player} />}
      </Show>
    </div>
  );
}
