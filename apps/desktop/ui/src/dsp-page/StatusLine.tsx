import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import { metaText } from '@digi/workbench-core/ui/dsp-report/result.ts';
import type { Baseline } from './baseline/baseline';
import { jobOf, progressText, type BaselineJob } from './baseline/baseline-run';

/** The line below the title: where the job is, or which result shows. */
export default function StatusLine(props: { baseline: Baseline; module: string }) {
  const job = () => jobOf(props.baseline.run.state());
  const result = () => props.baseline.results.of(props.module);
  const cancelled = () => {
    const run = props.baseline.run.state();
    return run.phase === 'cancelled' && run.module === props.module;
  };
  const unknown = () => {
    const freshness = result()?.freshness;
    return freshness?.state === 'unknown' ? freshness.why : undefined;
  };
  const Progress = (line: { job: BaselineJob }) => (
    <>
      <span>
        {line.job.module === props.module ? '' : `${line.job.module} · `}
        {progressText(line.job, deviceNameOf)}
      </span>
      <progress
        aria-label="Run progress"
        value={line.job.progress?.done ?? 0}
        max={Math.max(1, line.job.progress?.total ?? 1)}
      />
    </>
  );
  return (
    <div class="dsp-status" role="status">
      <Show
        when={job()}
        fallback={
          <Show when={result()}>
            {(shown) => (
              <>
                <span>{metaText(shown().report, deviceNameOf)}</span>
                <Show when={shown().freshness.state === 'outdated'}>
                  <strong class="dsp-warn">! Outdated</strong>
                </Show>
                <Show when={unknown()}>
                  {(why) => <strong class="dsp-warn">! Cannot compare with the module: {why()}</strong>}
                </Show>
                <Show when={shown().file}>
                  {(file) => (
                    <>
                      <span>File: {file()}</span>
                      <Button onClick={() => void props.baseline.results.closeFile(props.module)}>Close file</Button>
                    </>
                  )}
                </Show>
              </>
            )}
          </Show>
        }
      >
        {(held) => <Progress job={held()} />}
      </Show>
      <Show when={cancelled()}>
        <span>Run cancelled.</span>
      </Show>
      <Show when={props.baseline.results.notice()}>{(notice) => <span>{notice()}</span>}</Show>
    </div>
  );
}
