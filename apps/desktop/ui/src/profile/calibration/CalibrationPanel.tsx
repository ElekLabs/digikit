// The Calibration tab of the right-hand column (SidePanels.tsx): the run, fit and save section (CalibrationSection.tsx) and the active calibration,
// a dk.calibration/1 file kept per device that the Profile tab estimates DSP cycles with. The pane owns the run state (calibration-state.ts), so
// switching tabs never aborts a run; the Profile tab only learns through the hub (calibration-hub.ts) that a run is playing. The pane reads nothing
// itself: it asks the target's INFO once (when shown or when the target changes) for the device the active calibration belongs to.
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { Show, createEffect, createSignal, onCleanup, untrack, type JSX } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { requireInstalled } from '@digi/workbench-core/transfer/transfer-core.ts';
import { cardRefresh } from '../../card/card-state';
import { createDkProfLoader } from '../../dkprof-env';
import { deviceNameOf, deviceOfInfoPort } from '@digi/workbench-core/data/device-profiles.ts';
import CalibrationSection from './CalibrationSection';
import { calibrationTexts } from './calibration-data';
import { createCalibrator } from './calibration-backend';
import { createCalibrationState } from './calibration-state';
import type { CalibrationHub } from './calibration-hub';
import { errorText } from '@digi/error-text';
import '../../card/card-panel.css';
import '../profile-panel.css';

export default function CalibrationPanel(props: {
  visible: boolean;
  source: TargetBinding;
  host?: Host;
  hub: CalibrationHub;
  tabpanel?: { id: string; labelledBy: string };
}): JSX.Element {
  const app = useTransferApp();
  const { emulatorRuntime } = app.target;
  const onEmulator = () => props.source.target.kind === 'emulator';
  const prof = props.host ? createDkProfLoader(props.host) : undefined;

  // the device of the target, from its INFO port (`<id>-<version>`)
  const [port, setPort] = createSignal('');
  let latest: object | undefined;
  createEffect(() => {
    cardRefresh();

    if (props.source.target.kind === 'emulator') emulatorRuntime();
    if (!props.visible) return;
    untrack(() => {
      const mine = {};
      latest = mine;
      void props.source
        .session()
        .then((s) => s.info())
        .then((i) => latest === mine && setPort(i.port))
        .catch(() => latest === mine && setPort(''));
    });
  });
  const device = () => deviceOfInfoPort(port());
  const deviceName = () => {
    const d = device();
    const version = port().slice(port().indexOf('-') + 1);
    return d ? `${deviceNameOf(d)}${version && version !== port() ? ` ${version}` : ''}` : '';
  };

  // the run fails when the selected target changes under it
  const calibrator = createCalibrator({
    session: async () => props.source.session(),
    get rpc() {
      return onEmulator() ? props.host?.rpc : undefined;
    },
    get midi() {
      const sink = props.host?.ports.midi;
      return sink
        ? {
            send: async (bytes: Uint8Array) => {
              props.source.check();
              await sink.send(bytes);
            },
          }
        : undefined;
    },
    loadLibrary: app.loadLibrary,
    // Transfer installs on the selected target: only when this pane reads it, and only while it is still the target the run began on
    install: async (ids) => {
      props.source.check();
      requireInstalled(await app.backend.install(ids, () => {}));
    },
    prof: prof ?? (async () => Promise.reject(new Error('dkprof.wasm needs the desktop host'))),
    texts: calibrationTexts,
  });
  const calibration = createCalibrationState({
    calibrator: {
      ...calibrator,
      run: (opts) => app.jobs.runJob('Calibration', { group: 'target' }, () => calibrator.run(opts)),
    },
    emulator: onEmulator,
    visible: () => props.visible,
    blocked: () => app.jobs.busy('target'),
    onRunning: untrack(() => props.hub.setCalibrating),
  });
  onCleanup(() => calibration.dispose());

  const active = () => props.hub.active.get(device());
  const [error, setError] = createSignal('');
  let loadInput: HTMLInputElement | undefined;
  const loadActive = async (file: File | undefined) => {
    if (!file) return;
    try {
      const refused = props.hub.active.load(file.name, await file.text(), device());
      setError(refused ?? '');
    } catch (e) {
      setError(`${file.name}: ${errorText(e)}`);
    }
  };

  return (
    <aside
      class="card-panel profile-panel"
      id={props.tabpanel?.id}
      role={props.tabpanel ? 'tabpanel' : undefined}
      aria-labelledby={props.tabpanel?.labelledBy}
      aria-label={props.tabpanel ? undefined : 'Calibration'}
      hidden={!props.visible}
    >
      <div class="card-body">
        <div class="prof-sec cal-active">
          <div class="sec-head">
            <span class="title">Active calibration</span>
            <span class="num">{deviceName()}</span>
          </div>
          <div class="cal-bar">
            <span class="cal-target" classList={{ dim: !active() }}>
              {active() ? active()!.name : 'none'}
            </span>
            <button type="button" class="act quiet" disabled={calibration.running()} onClick={() => loadInput?.click()}>
              Load…
            </button>
            <button
              type="button"
              class="act quiet"
              disabled={!active()}
              onClick={() => {
                props.hub.active.clear(device());
                setError('');
              }}
            >
              Clear
            </button>
            <input
              ref={loadInput}
              type="file"
              hidden
              accept=".json,application/json"
              onChange={(e) => {
                void loadActive(e.currentTarget.files?.[0]);
                e.currentTarget.value = '';
              }}
            />
          </div>
          <Show when={error()}>
            <p class="err" role="alert">
              {error()}
            </p>
          </Show>
          <span class="hint">
            The Profile tab adds estimated device cycles to the DSP rows of the emulator with it. Kept for this device.
          </span>
        </div>
        <Show when={props.host}>
          <CalibrationSection
            state={calibration}
            host={props.host}
            target={`${onEmulator() ? 'Emulator' : 'USB'} ${deviceName()}`.trim()}
            emulator={onEmulator()}
          />
        </Show>
      </div>
    </aside>
  );
}
