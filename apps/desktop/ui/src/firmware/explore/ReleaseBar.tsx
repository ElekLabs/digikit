// The release the tab looks at, and how old its database is; on the row of the page's tabs.
import { For, Show, type JSX } from 'solid-js';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Exploration } from './exploration';

export default function ReleaseBar(props: { exploration: Exploration }): JSX.Element {
  const date = () => {
    const built = props.exploration.databases().find((database) => database.buildDate)?.buildDate;
    return built
      ? new Date(built).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' })
      : '';
  };
  return (
    <div class="explore-release">
      <select aria-label="Firmware" onChange={(event) => props.exploration.chooseRelease(event.currentTarget.value)}>
        <For each={settled(props.exploration.releases)}>
          {(release) => (
            <option value={release.sha256} selected={release.sha256 === props.exploration.release()}>
              {deviceNameOf(release.device)} · OS {release.firmware}
            </option>
          )}
        </For>
      </select>
      <Show when={date()}>
        <span class="explore-muted">database of {date()}</span>
      </Show>
    </div>
  );
}
