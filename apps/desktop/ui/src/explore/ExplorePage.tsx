// The Explore page: what is in a firmware release, as a list or a map, and the catalog view behind a link.
// It owns what is searched and open (the exploration) and which of the two views is up, for as long as the app runs.
import { Show, createComputed, createSignal, on, type JSX } from 'solid-js';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { LiveRun } from '@digi/workbench-core/live/live-run.ts';
import type { TargetCaptures } from '@digi/workbench-core/profile/target-captures.ts';
import type { StageFiles } from '@digi/workbench-core/profile/stage-table.ts';
import type { ActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';
import { createCaptureStages } from './path/capture-stages';
import FirmwareCatalog, { type CatalogSelection } from './catalog/FirmwareCatalog';
import ExploreView from './ExploreView';
import ReleaseBar from './ReleaseBar';
import { createExploration } from './exploration';
import './explore.css';

/** What the shell asks of the page: a function's page, or the catalog at a release. Each new object is a new request. */
export type ExploreRequest =
  { view: 'function'; sha256: string; cpu: FirmwareCpu; entry: number } | ({ view: 'catalog' } & CatalogSelection);

export const exploreUnavailable = (host: Host) => (host.symbols?.explore ? undefined : 'Desktop app only');

export const catalogUnavailable = (host: Host) => (host.symbols?.catalogFrame ? undefined : 'Desktop app only');

export default function ExplorePage(props: {
  shown: boolean;
  host: Host;
  request?: ExploreRequest;
  source?: TargetBinding;
  imageRevision?: unknown;
  imageFor(source: TargetBinding): Promise<string | undefined>;
  settings(): void;
  /** The place the request came from, by name, when there is a way back to it. */
  returnTo?: string;
  back(): void;
  databasesChanged?(): void;
  liveRun?: LiveRun;
  installDebug?(): void;
  /** What the signal path shows numbers from. */
  captures?: TargetCaptures;
  stageFiles: StageFiles;
  calibrations: ActiveCalibrations;
}): JSX.Element {
  const [view, setView] = createSignal<'explore' | 'catalog'>('explore');
  const [selection, setSelection] = createSignal<CatalogSelection>();
  /** The catalog was opened by the link here: its way back is to Explore. */
  const [linked, setLinked] = createSignal(false);
  const captureStages = createCaptureStages(props);
  const exploration = createExploration({
    get host() {
      return props.host.symbols?.explore;
    },
    get source() {
      return props.source;
    },
    get imageRevision() {
      return props.imageRevision;
    },
    get liveRun() {
      return props.liveRun;
    },
    installDebug: () => props.installDebug?.(),
    databasesChanged: () => props.databasesChanged?.(),
    imageFor: (source) => props.imageFor(source),
    get captures() {
      return props.captures;
    },
    stagesOf: captureStages.stagesOf,
    calibrationOf: captureStages.calibrationOf,
  });

  createComputed(
    on(
      () => props.request,
      (request) => {
        if (!request) return;
        if (request.view === 'function') {
          exploration.openFunction(request.sha256, request.cpu, request.entry);
          setView('explore');
          return;
        }
        setSelection({ sha256: request.sha256, entry: request.entry, path: request.path });
        setLinked(false);
        setView('catalog');
      },
    ),
  );

  function openCatalog() {
    const sha256 = exploration.release();
    setSelection(sha256 ? { sha256 } : undefined);
    setLinked(true);
    setView('catalog');
  }
  const outside = () => !linked() && props.returnTo !== undefined;

  return (
    <Show when={props.shown}>
      <div class="explore-page-frame">
        <Show
          when={view() === 'explore'}
          fallback={
            <FirmwareCatalog
              symbols={props.host.symbols!}
              selection={selection()}
              source={props.source}
              imageRevision={props.imageRevision}
              imageFor={(source) => props.imageFor(source)}
              select={setSelection}
              settings={() => props.settings()}
              back={() => (outside() ? props.back() : setView('explore'))}
              backTo={outside() ? props.returnTo : 'Explore'}
            />
          }
        >
          <div class="explore-head">
            <ReleaseBar exploration={exploration} />
            <Show when={!catalogUnavailable(props.host)}>
              <button type="button" class="explore-link" onClick={openCatalog}>
                Catalog
              </button>
            </Show>
          </div>
          <ExploreView
            exploration={exploration}
            back={props.returnTo === undefined ? undefined : () => props.back()}
            backTo={props.returnTo}
          />
        </Show>
      </div>
    </Show>
  );
}
