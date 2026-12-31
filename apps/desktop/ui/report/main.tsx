// The exported report page: the shared report view over the data that `dsp-quality` put into the file. It opens from disk
// and asks for nothing over the network.
import { For, createSignal } from 'solid-js';
import { Select } from '@digi/module-ui/ui';
import { render } from 'solid-js/web';
import ReportView from '@digi/workbench-core/ui/dsp-report/ReportView.tsx';
import { createSoundPlayer } from '@digi/workbench-core/ui/dsp-report/sound-player.ts';
import type { ReportSet } from '@digi/workbench-core/ui/dsp-report/result.ts';
import { palettes, themes } from '../src/appearance';
import '@fontsource-variable/archivo';
import '@fontsource/jetbrains-mono';
import './styles.css';

const data = JSON.parse(document.getElementById('dsp-report-data')!.textContent) as ReportSet;
const root = document.documentElement;

const player = createSoundPlayer();

/** A select that sets one of the page's two look attributes. */
function Look(props: { label: string; name: 'theme' | 'palette'; choices: Record<string, string> }) {
  const [picked, setPicked] = createSignal<string>();
  const chosen = () => picked() ?? root.dataset[props.name];
  return (
    <label>
      {props.label}{' '}
      <Select
        value={chosen()}
        onChange={(event) => {
          root.dataset[props.name] = event.currentTarget.value;
          setPicked(event.currentTarget.value);
        }}
      >
        <For each={Object.entries(props.choices)}>
          {([id, name]) => (
            <option value={id} selected={id === chosen()}>
              {name}
            </option>
          )}
        </For>
      </Select>
    </label>
  );
}

render(
  () => (
    <>
      <header class="page-bar">
        <h1>DSP</h1>
        <Look label="Theme" name="theme" choices={themes} />
        <Look label="Palette" name="palette" choices={palettes} />
      </header>
      <For each={data.reports} fallback={<p>No result in this file.</p>}>
        {(report) => <ReportView report={report} player={player} />}
      </For>
    </>
  ),
  document.getElementById('app')!,
);
