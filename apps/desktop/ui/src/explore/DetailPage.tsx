// The page of what is open, beside the list or beside the map.
import { Match, Switch, type JSX } from 'solid-js';
import FunctionPage from './FunctionPage';
import ParameterPage from './ParameterPage';
import type { Exploration } from './exploration';

export default function DetailPage(props: { exploration: Exploration }): JSX.Element {
  return (
    <Switch>
      <Match when={props.exploration.page()?.function}>
        {(found) => (
          <FunctionPage of={found()} open={props.exploration.open} openPair={props.exploration.pairLink(found())} />
        )}
      </Match>
      <Match when={props.exploration.page()?.parameter}>
        {(found) => <ParameterPage of={found()} open={props.exploration.open} />}
      </Match>
      <Match when={props.exploration.page()}>
        <p class="explore-note">This database does not have it.</p>
      </Match>
      <Match when={!props.exploration.item()}>
        <p class="explore-note">Select a parameter or a function.</p>
      </Match>
    </Switch>
  );
}
