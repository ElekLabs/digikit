// The signal path: the tracks, and the chosen track's way from top to bottom under its load.
import { Show, type JSX } from 'solid-js';
import type { Exploration } from '../exploration';
import PathLoad from './PathLoad';
import PathPicture from './PathPicture';
import TrackList from './TrackList';
import './path.css';

export default function PathView(props: { exploration: Exploration }): JSX.Element {
  const model = () => props.exploration.path;
  return (
    <Show when={model().path()} fallback={<p class="explore-note">No signal path for this release.</p>}>
      {(picture) => (
        <div class="path-frame-size">
          <div class="path-view">
            <TrackList path={model()} />
            <div class="path-main">
              <PathLoad path={model()} />
              <PathPicture exploration={props.exploration} picture={picture()} />
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
