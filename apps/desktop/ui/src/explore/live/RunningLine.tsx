// What the live measurement says of the list and the map, and the way to the release that runs when another one is
// shown.
import { Show, type JSX } from 'solid-js';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Exploration } from '../exploration';
import { releaseName } from '../release-name';
import { runningStatus } from './running-status';

export default function RunningLine(props: {
  exploration: Exploration;
  /** Said while the measurement has nothing to say. */
  otherwise?: string;
}): JSX.Element {
  const status = () => runningStatus(props.exploration.running.state(), props.exploration.release());
  const runs = () => {
    const release = props.exploration.running.elsewhere()?.release;
    return release ? settled(props.exploration.releases)?.find((of) => of.sha256 === release) : undefined;
  };
  return (
    <>
      <span role="status" classList={{ 'explore-error': status()?.failed }}>
        {status()?.text ?? props.otherwise}
      </span>
      <Show when={status()?.more}>
        {(more) => (
          <span class="explore-muted" title={more().detail}>
            {' '}
            {more().text}
          </span>
        )}
      </Show>
      <Show when={props.exploration.running.needsDebug()}>
        <button type="button" class="explore-chip" onClick={() => props.exploration.running.installDebug()}>
          Install Debug
        </button>
      </Show>
      <Show when={runs()}>
        {(release) => (
          <button type="button" class="explore-chip" onClick={() => props.exploration.chooseRelease(release().sha256)}>
            Show {releaseName(release())}
          </button>
        )}
      </Show>
    </>
  );
}
