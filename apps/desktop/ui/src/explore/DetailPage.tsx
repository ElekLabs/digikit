// The page of what is open, beside the list or beside the map.
import { Match, Show, Switch, type JSX } from 'solid-js';
import FunctionPage from './FunctionPage';
import ParameterPage from './ParameterPage';
import RunningFacts from './live/RunningFacts';
import StagePage from './path/StagePage';
import type { Exploration } from './exploration';

export default function DetailPage(props: { exploration: Exploration }): JSX.Element {
  return (
    <Switch>
      <Match when={props.exploration.item()?.kind === 'stage'}>
        <StagePage exploration={props.exploration} />
      </Match>
      <Match when={props.exploration.page()?.function}>
        {(found) => (
          <FunctionPage
            of={found()}
            open={props.exploration.open}
            openPair={props.exploration.pairLink(found())}
            running={
              <Show when={props.exploration.running.on()}>
                <RunningFacts
                  running={props.exploration.running}
                  of={found()}
                  release={props.exploration.release()!}
                  open={props.exploration.open}
                />
              </Show>
            }
          />
        )}
      </Match>
      <Match when={props.exploration.page()?.parameter}>
        {(found) => <ParameterPage of={found()} open={props.exploration.open} />}
      </Match>
      <Match when={props.exploration.page()}>
        <p class="explore-note">Not in this database.</p>
      </Match>
      <Match when={!props.exploration.item()}>
        <p class="explore-note">
          {props.exploration.mode() === 'path' ? 'Select a step.' : 'Select a parameter or a function.'}
        </p>
      </Match>
    </Switch>
  );
}
