import { Show, type JSX } from 'solid-js';
import { ASSET_TEXT, type AssetGroups } from '@digi/workbench-core/assets/asset-status.ts';
import type { Job } from '@digi/workbench-core/jobs/jobs-core.ts';
import type { NativeAudioStatus } from '@digi/workbench-core/runtime/runtime.ts';
import { percent, type DeviceHealth } from '../target/device-health';
import { Icon, SPEAKER, WARNING } from '../icons';
import { pgoWarning, type BuildInfo } from '../emulator/pgo-warning';
import { formatUnderrunRate } from '../profile/underrun-rate';

function Meter(props: { value: number; worst?: number; tone?: 'teal' | 'amber'; indeterminate?: boolean }) {
  const pct = (v: number) => `${Math.max(0, Math.min(100, v))}%`;
  return (
    <span class="meter" classList={{ indeterminate: props.indeterminate }} aria-hidden="true">
      <b class={props.tone ?? 'teal'} style={{ width: pct(props.value) }} />
      <Show when={props.worst !== undefined}>
        <u style={{ left: pct(props.worst!) }} />
      </Show>
    </span>
  );
}

const GROUPS = ['app', 'compiler'] as const;
const assetsBuilding = (assets?: AssetGroups): string | undefined => {
  const group = GROUPS.find((g) => assets?.[g].state === 'building');
  return group && ASSET_TEXT[group].building;
};
/** The warning of the status bar: a failed build first, then a group that is not built. */
const assetsProblem = (assets?: AssetGroups): { text: string; title: string } | undefined => {
  for (const group of GROUPS) {
    const status = assets?.[group];
    if (status?.state === 'failed') return { text: ASSET_TEXT[group].failed, title: `See ${status.log}` };
  }
  const group = GROUPS.find((g) => assets?.[g].state === 'missing');
  return group && { text: ASSET_TEXT[group].missing, title: `Run ${ASSET_TEXT[group].build}` };
};

export default function StatusBar(props: {
  isEmulator: boolean;
  inactive: boolean;
  label: string;
  remoteAudio: JSX.Element;
  /** Shown while something measures the target (`MeasuringStatus`). */
  measuring?: JSX.Element;
  outputDevice?: NativeAudioStatus['output_device'];
  dspOff: boolean;
  rate?: number;
  /** The emulator's firmware is booting (`jobs.starting`: the phase, '' without one): no CPU figures yet, so no real-time reading. */
  starting?: string;
  buildInfo?: BuildInfo;
  /** Underruns per minute over the last minute (underrun-rate.ts). */
  underrunRate?: number;
  load?: NativeAudioStatus['load'];
  remoteHealth?: Pick<DeviceHealth, 'cpu' | 'dsp'>;
  currentJob?: Job;
  /** The background asset build (`createAssetStatus`); it is no job. */
  assets?: AssetGroups;
  jobCount: number;
  statusMessage: string;
  unreadErrors: number;
  /** The readings are buttons: they open the Performance instrument in the dock, on its Metrics view (the rate, the underruns) or on the utilization. */
  onShowPerformance(view: 'Utilization' | 'Metrics'): void;
  /** The job, the new errors and the asset build open the Log in the dock. */
  onShowLog(): void;
  /** A click on a job that writes a flash opens the Firmware page instead. */
  onOpenFlash(): void;
  /** The PGO warning opens Settings at the PGO profile. */
  onShowPgo(): void;
}) {
  return (
    <footer class="statusbar" data-testid="status-bar">
      <div class="status-readings">
        <span>
          <i
            class="dot"
            classList={{
              paused: props.inactive,
            }}
          />
          {props.label}
        </span>
        {props.remoteAudio}
        {props.measuring}
        <Show when={props.isEmulator && props.outputDevice}>
          <span>
            <Icon d={SPEAKER} />
            {props.outputDevice}
          </span>
        </Show>
        <Show when={props.dspOff}>
          <span title="Audio speed shows while the DSP runs.">DSP off</span>
        </Show>
        <Show when={props.isEmulator && props.starting !== undefined}>
          <span title="The emulator is booting. Speed shows once it runs.">
            Starting…{props.starting ? ` ${props.starting}` : ''}
          </span>
        </Show>
        <Show when={props.isEmulator && props.starting === undefined && props.rate !== undefined}>
          <button
            type="button"
            class="reading"
            title="Emulated audio seconds per real second. Click for history."
            onClick={() => props.onShowPerformance('Metrics')}
          >
            {props.rate!.toFixed(2)}× real time
            <Meter value={props.rate! * 100} tone="amber" />
          </button>
        </Show>
        <Show when={props.isEmulator && pgoWarning(props.buildInfo)}>
          {(w) => (
            <button type="button" class="reading warn pgo" title={w().title} onClick={props.onShowPgo}>
              <Icon d={WARNING} />
              {w().label}
            </button>
          )}
        </Show>
        <Show when={props.isEmulator && props.underrunRate !== undefined}>
          <button
            type="button"
            class="reading"
            classList={{ warn: (props.underrunRate ?? 0) > 0 }}
            title="Audio underruns in the last minute. Click for history."
            onClick={() => props.onShowPerformance('Metrics')}
          >
            {formatUnderrunRate(props.underrunRate!)}
          </button>
        </Show>
        <Show when={props.isEmulator && props.load}>
          <button
            type="button"
            class="reading"
            title="Estimated ColdFire load of the real chip. Click for history."
            onClick={() => props.onShowPerformance('Utilization')}
          >
            CF {Math.round(props.load!.cf.real_pct)}%
            <Meter value={props.load!.cf.real_pct} />
          </button>
          <Show when={props.load!.dsp}>
            <button
              type="button"
              class="reading"
              title="Estimated SHARC load. Click for history."
              onClick={() => props.onShowPerformance('Utilization')}
            >
              DSP est. {Math.round(props.load!.dsp!.real_pct)}%
              <Meter value={props.load!.dsp!.real_pct} worst={props.load!.dsp!.real_high_pct} />
            </button>
          </Show>
        </Show>
        <Show when={!props.isEmulator}>
          <button
            type="button"
            class="reading"
            title="Show the utilization"
            onClick={() => props.onShowPerformance('Utilization')}
          >
            CF {percent(props.remoteHealth?.cpu)}
          </button>
          <button
            type="button"
            class="reading"
            title="Show the utilization"
            onClick={() => props.onShowPerformance('Utilization')}
          >
            DSP {percent(props.remoteHealth?.dsp)}
          </button>
        </Show>
        <Show when={assetsProblem(props.assets)}>
          {(problem) => (
            <button type="button" class="reading warn" title={problem().title} onClick={props.onShowLog}>
              <Icon d={WARNING} />
              {problem().text}
            </button>
          )}
        </Show>
        <span class="sp" />
        <Show
          when={props.currentJob}
          fallback={
            <>
              <Show when={props.statusMessage}>
                <span class="muted" title={props.statusMessage}>
                  {props.statusMessage}
                </span>
              </Show>
              {/* the background asset build is no job: it has a meter only while no job shows one */}
              <Show when={assetsBuilding(props.assets)}>
                {(text) => (
                  <button type="button" class="job" title={text()} aria-label={text()} onClick={props.onShowLog}>
                    <Meter value={0} tone="amber" indeterminate />
                  </button>
                )}
              </Show>
            </>
          }
        >
          {(job) => (
            <button
              type="button"
              class="job"
              title={job().label}
              aria-label={`${job().label}, open ${job().writesFlash ? 'the Firmware page' : 'the Log'}`}
              onClick={() => (job().writesFlash ? props.onOpenFlash() : props.onShowLog())}
            >
              <Meter value={(job().progress ?? 0) * 100} tone="amber" indeterminate={job().progress === undefined} />
              <Show when={job().progress !== undefined}>
                <span>{Math.round(job().progress! * 100)}%</span>
              </Show>
              <Show when={props.jobCount > 1}>
                <span class="more">+{props.jobCount - 1}</span>
              </Show>
            </button>
          )}
        </Show>
      </div>
      <Show when={props.unreadErrors > 0}>
        <button type="button" class="sb" title="Show the Log" onClick={props.onShowLog}>
          <b class="badge">
            {props.unreadErrors} error{props.unreadErrors === 1 ? '' : 's'}
          </b>
        </button>
      </Show>
    </footer>
  );
}
