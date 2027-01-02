// The selected target’s inspector. Each binding owns its panel reads and calibration run.
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { For, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount, untrack, type JSX } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import MemoryPanel from '../memory/MemoryPanel';
import type { SpanRecording } from '../profile/span-recording';
import type { PerformanceView } from '../profile/PerformancePanel';
import type { PerformanceCapture } from '@digi/workbench-core/profile/performance-capture.ts';
import ProfilePanel from '../profile/ProfilePanel';
import type { ProfilerLoan } from '@digi/workbench-core/live/profiler-loan.ts';
import CalibrationPanel from '../profile/calibration/CalibrationPanel';
import type { TargetCaptures } from '@digi/workbench-core/profile/target-captures.ts';
import type { ActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';
import { createCalibrationHub } from '../profile/calibration/calibration-hub';
import type { StageFiles } from '@digi/workbench-core/profile/stage-table.ts';
import { TAB_LABEL, inspectorNote, shownTab, type InspectorTab } from './inspector-core';
import type { LayoutOwner } from './layout';
import { INSPECTOR_MIN_PX, clampInspectorIn, inspectorMax } from './dock-layout';
import '../card/card-panel.css';

export default function SidePanels(props: {
  /** The host of the Profile panel (the emulator's `cf.profile` and `sharc.profile`, the save dialog). */
  host?: Host;
  /** Passed on to the Profile panel. */
  profiler?: ProfilerLoan;
  /** The files of the stage profile, passed on to the Profile panel. */
  stageFiles: StageFiles;
  calibrations: ActiveCalibrations;
  captures?: TargetCaptures;
  visible: boolean;
  active?: boolean;
  /** The emulator's boot is under way (the controller's job, the firmware's load or the workspace's card): the same fact for every tab. */
  starting?: boolean;
  collectSpans?: boolean;
  liveDsp?: boolean;
  savedCapture?: PerformanceCapture;
  showCaptureControls?(view?: PerformanceView): void;
  openCapture?(): void;
  captureContext?: import('../profile/recorder').SessionCaptureContextOf;
  profileGeneration?: number;
  onSpanRecording?(recording?: SpanRecording): void;
  openCatalog?(path: string, sha256: string, entry: number, from?: HTMLElement): void;
  /** The layout owner: whether the column is open, its tab and width. */
  dock: LayoutOwner;
  source: TargetBinding;
}): JSX.Element {
  const { dock } = props;
  // shared by the Profile and Calibration tabs: a run in progress, and the calibration kept per device
  const hub = createCalibrationHub(untrack(() => props.calibrations));
  const offered = (): InspectorTab[] => ['memory', 'profile', ...(props.host ? (['calibration'] as const) : [])];
  const tab = () => shownTab(dock.inspectorTab(), offered());
  const shown = (t: InspectorTab) => props.visible && dock.inspectorOpen() && tab() === t;
  // memos, so a panel's effects run when whether it shows changes, not on each change of what that is computed from (the emulator's status polls)
  const readsMemo = (t: InspectorTab) => createMemo(() => shown(t) && (props.active ?? true));
  const readsMemory = readsMemo('memory');
  const readsCalibration = readsMemo('calibration');
  const shownProfile = createMemo(() => shown('profile'));
  const tabpanel = (t: InspectorTab) =>
    offered().length > 1 ? { id: `side-panel-${t}`, labelledBy: `side-tab-${t}` } : undefined;
  const pick = (t: InspectorTab, focus = false) => {
    // a column with one tab must not overwrite the choice made on the Emulator page
    if (offered().length > 1) dock.setInspectorTab(t);
    dock.setInspectorOpen(true);
    if (focus) requestAnimationFrame(() => document.getElementById(`side-tab-${t}`)?.focus());
  };
  const onTabKey = (e: KeyboardEvent) => {
    const list = offered();
    const i = list.indexOf(tab());
    let next: InspectorTab;
    if (e.key === 'ArrowRight') next = list[(i + 1) % list.length]!;
    else if (e.key === 'ArrowLeft') next = list[(i - 1 + list.length) % list.length]!;
    else if (e.key === 'Home') next = list[0]!;
    else if (e.key === 'End') next = list[list.length - 1]!;
    else return;
    e.preventDefault();
    pick(next, true);
  };
  // the width: the saved one, or what the tab gives (the CSS width); a drag shows at once and is saved when it ends
  let column: HTMLDivElement | undefined;
  const [dragWidth, setDragWidth] = createSignal<number>();
  // the window's width: the column never takes more than its share of it, and a saved width is kept within it when the window shrinks
  const [windowPx, setWindowPx] = createSignal(window.innerWidth);
  const onResize = () => setWindowPx(window.innerWidth);
  onMount(() => window.addEventListener('resize', onResize));
  onCleanup(() => window.removeEventListener('resize', onResize));
  const widthPx = () => {
    const px = dragWidth() ?? dock.inspectorWidth();
    return px === undefined ? undefined : clampInspectorIn(px, windowPx());
  };
  const measured = () => Math.round(column?.getBoundingClientRect().width ?? INSPECTOR_MIN_PX);
  // the line under the chosen tab slides to it
  let tabsEl: HTMLDivElement | undefined;
  const [ink, setInk] = createSignal({ x: 0, w: 0 });
  // measured again when the column shows (a hidden column measures 0)
  createEffect(
    on([tab, dock.inspectorOpen, () => offered().length, () => props.visible], () =>
      requestAnimationFrame(() => {
        const chosen = tabsEl?.querySelector<HTMLElement>('.side-tab.on');
        if (chosen) setInk({ x: chosen.offsetLeft, w: chosen.offsetWidth });
      }),
    ),
  );
  return (
    <div
      class="side-col"
      ref={column}
      classList={{
        rail: !dock.inspectorOpen(),
        wide: dock.inspectorOpen() && (tab() === 'profile' || tab() === 'calibration'),
        resizing: dragWidth() !== undefined,
      }}
      style={dock.inspectorOpen() ? { width: widthPx() !== undefined ? `${widthPx()}px` : undefined } : undefined}
      hidden={!props.visible}
    >
      <Show when={dock.inspectorOpen()}>
        <div
          class="side-resize"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize inspector"
          aria-valuemin={INSPECTOR_MIN_PX}
          aria-valuemax={inspectorMax(windowPx())}
          aria-valuenow={widthPx()}
          tabIndex={0}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            setDragWidth(measured());
          }}
          onPointerMove={(e) => {
            if (dragWidth() === undefined || !column) return;
            setDragWidth(clampInspectorIn(column.getBoundingClientRect().right - e.clientX, windowPx()));
          }}
          onPointerUp={() => {
            const px = dragWidth();
            if (px !== undefined) dock.setInspectorWidth(px);
            setDragWidth(undefined);
          }}
          onPointerCancel={() => setDragWidth(undefined)}
          onDblClick={() => dock.setInspectorWidth(undefined)}
          onKeyDown={(e) => {
            // the handle is on the left edge: an arrow towards the page makes the column wider
            const step = e.key === 'ArrowLeft' ? 24 : e.key === 'ArrowRight' ? -24 : 0;
            if (!step) return;
            e.preventDefault();
            dock.setInspectorWidth(clampInspectorIn((widthPx() ?? measured()) + step, windowPx()));
          }}
        />
      </Show>
      <div class="side-head">
        <Show when={dock.inspectorOpen()}>
          <Show
            when={offered().length > 1}
            fallback={
              <span class="side-title" id={`side-tab-${tab()}`}>
                {TAB_LABEL[tab()]}
              </span>
            }
          >
            {/* oxlint-disable-next-line jsx-a11y/interactive-supports-focus -- keys of the focusable tabs bubble to the tablist (roving tabindex) */}
            <div class="side-tabs" role="tablist" aria-label="Inspector" ref={tabsEl} onKeyDown={onTabKey}>
              <For each={offered()}>
                {(t) => (
                  <button
                    type="button"
                    role="tab"
                    id={`side-tab-${t}`}
                    aria-controls={`side-panel-${t}`}
                    aria-selected={tab() === t}
                    tabindex={tab() === t ? 0 : -1}
                    class="side-tab"
                    classList={{ on: tab() === t }}
                    onClick={() => pick(t)}
                  >
                    {TAB_LABEL[t]}
                  </button>
                )}
              </For>
              <span
                class="side-ink"
                aria-hidden="true"
                style={{ transform: `translateX(${ink().x}px)`, width: `${ink().w}px` }}
              />
            </div>
          </Show>
        </Show>
        <span class="sp" />
        <button
          type="button"
          class="side-fold"
          aria-expanded={dock.inspectorOpen()}
          aria-label={dock.inspectorOpen() ? 'Close inspector' : 'Open inspector'}
          title={dock.inspectorOpen() ? 'Close the inspector.' : `Open the inspector on ${TAB_LABEL[tab()]}.`}
          onClick={() => {
            const opening = !dock.inspectorOpen();
            dock.setInspectorOpen(opening);
            if (opening) requestAnimationFrame(() => document.getElementById(`side-tab-${tab()}`)?.focus());
          }}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M6 3L11 8L6 13"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </button>
      </div>
      <Show when={!dock.inspectorOpen()}>
        <div class="side-rail-tabs">
          <For each={offered()}>
            {(t) => (
              <button
                type="button"
                class="side-rail-tab"
                classList={{ on: tab() === t }}
                title={`Open ${TAB_LABEL[t]}`}
                onClick={() => pick(t, true)}
              >
                {TAB_LABEL[t]}
              </button>
            )}
          </For>
        </div>
      </Show>
      <Show when={props.visible && dock.inspectorOpen() && !(props.active ?? true) && tab() !== 'profile'}>
        <p class="side-empty">{inspectorNote({ answers: false, starting: !!props.starting })}</p>
      </Show>
      <MemoryPanel
        visible={readsMemory()}
        source={props.source}
        starting={props.starting}
        tabpanel={tabpanel('memory')}
      />
      <Show when={props.profileGeneration ?? 1} keyed>
        {(_generation) => (
          <ProfilePanel
            visible={shownProfile()}
            active={props.active}
            liveDsp={props.liveDsp}
            savedCapture={props.savedCapture}
            showCaptureControls={props.showCaptureControls}
            openCapture={props.openCapture}
            captureContext={props.captureContext}
            collectSpans={props.collectSpans && (props.active ?? true)}
            onSpanRecording={props.onSpanRecording}
            openCatalog={props.openCatalog}
            source={props.source}
            host={props.host}
            profiler={props.profiler}
            stageFiles={props.stageFiles}
            captures={props.captures}
            hub={hub}
            tabpanel={tabpanel('profile')}
          />
        )}
      </Show>
      <Show when={props.host}>
        <CalibrationPanel
          visible={readsCalibration()}
          source={props.source}
          host={props.host}
          hub={hub}
          tabpanel={tabpanel('calibration')}
        />
      </Show>
    </div>
  );
}
