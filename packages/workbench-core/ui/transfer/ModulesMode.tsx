// Transfer page, Modules mode. On your computer: the modules of the library (the repository's, listed from their manifests, and the imported ones) in their groups, and "Add .dkm" or a drop for a module from outside it. On device: what the card holds. The page speaks the
// upload protocol itself, in TypeScript (packages/workbench-core/src/modules), over the selected target; no process is started. Install compiles the ticked source
// modules for the device (the bundled WebAssembly compiler), then uploads and verifies each ticked module on the card; that is all. The device's selection is the device's own: the user selects the module
// in MODULES on the device, then applies and restarts there. Restart only restarts the device and reports what loaded. Delete removes the
// ticked files from the card; a loaded module stays loaded until the restart.
import { Show, createResource, createSignal, type JSX } from 'solid-js';
import { type PageCtx } from './TransferParts.tsx';
import type { ModulePageLinks } from '../../src/module-ui/page-open-action.ts';
import { createPackageJobs, type PackageJobResult } from '../../src/transfer/package-job.ts';
import { noteActivity } from '../../src/transfer/activity.ts';
import ModuleFilesArea from './ModuleFilesArea.tsx';
import type { ModuleFileClient } from '@digi/module-ui';
import { logTransferEvent } from '../../src/transfer/event-log.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';
import SplitPane from './SplitPane.tsx';
import LibraryPane from './LibraryPane.tsx';
import OnDevicePane from './OnDevicePane.tsx';
import {
  applyEvent,
  applyVerified,
  eventText,
  hasLogLine,
  endStatus,
  requireInstalled,
  type TransferEvent,
  type TransferRow,
} from '../../src/transfer/transfer-core.ts';
import { settled } from '../settled.ts';
import './target-select.css';

const WHY = {
  'no-support': 'Module support not found.',
  incomplete: 'The update is not complete.',
  other: 'The system package on the card is not current.',
} as const;

/** `pages`: the sidebar pages of loaded modules (a loaded row with a page gets Open). `onFlash`: the firmware page. */
export default function ModulesMode(props: {
  ctx: PageCtx;
  pages?: ModulePageLinks;
  onFlash?: () => void;
}): JSX.Element {
  const { busy, run } = props.ctx;
  const app = useTransferApp();
  const { env } = app;
  const { browsing, lastView, progress, setLog, setProgress, setVerified, verified } = app.state;
  const coreOnly = () => lastView()?.coreOnly === true && !browsing();
  const packages = createPackageJobs(app);
  const emulatorBusy = () => app.target.target().kind === 'emulator' && app.jobs.busy('emulator');
  // read again after each listing of the card: the offer follows what the card holds
  const [offer] = createResource(
    () => (browsing() ? undefined : lastView()),
    async () => packages?.offer().catch(() => undefined),
  );
  // the offer decides; an app with no system package to give can only say that module support is absent
  const offerInstall = () => {
    if (browsing()) return undefined;
    if (!packages) return coreOnly() ? ('no-support' as const) : undefined;
    return settled(offer)?.install;
  };
  const offerBack = () => !browsing() && settled(offer)?.back === true;
  const offerRemove = () => !browsing() && settled(offer)?.remove === true;
  const offerFailed = () => !browsing() && settled(offer)?.failed === true;
  /** A complete update with its old files kept: a quiet line, not a fault. */
  const offerKept = () => !offerInstall() && !browsing() && settled(offer)?.complete === true;
  /** What the way back asked the user to read; the next click goes all the same. */
  const [warned, setWarned] = createSignal<string[]>();
  /** Why the last install asked for a flash. */
  const [flashNeeded, setFlashNeeded] = createSignal<string>();

  const packageJob = (what: string, job: () => Promise<PackageJobResult>) =>
    run(what, async () => {
      setLog([]);
      setProgress(undefined);
      setFlashNeeded(undefined);
      setWarned(undefined);
      const result = await job();
      setWarned(result.warnings);
      setFlashNeeded(result.flashNeeded);
      setLog(result.lines);
    });
  const installSystemPackage = () =>
    packages && packageJob('Installing system package', () => packages.install(offerFailed()));
  const putOldPackageBack = () => {
    const read = warned();
    return packages && packageJob('Putting the old system package back', () => packages.putBack(read));
  };

  const removeOldFiles = () => packages && packageJob('Removing the old files', () => packages.removeOld());

  const onEvent = (e: TransferEvent) => {
    noteActivity();
    const p = progress();
    if (p) setProgress(applyEvent(p, e));
    setVerified(applyVerified(verified(), e));
    if (hasLogLine(e)) {
      setLog((l) => [...l, eventText(e)]);
      logTransferEvent(app, e);
    }
  };
  /** Run a transfer job with a progress bar: an error shows on the bar and is thrown on; `done` is the text after a success. */
  const job = async (work: () => Promise<void>, done: () => string) => {
    setLog([]);
    try {
      await work();
    } catch (e) {
      const p = progress();
      if (p) setProgress({ ...p, message: endStatus(e) });
      throw e;
    }
    const p = progress();
    if (p) setProgress({ ...p, message: done() });
  };
  const label = (r: TransferRow) => r.label ?? r.name;

  // The module whose row was clicked. The tick stays install/delete only: a row whose module has a [files] table is selected by a click
  // without being ticked; its files area shows under the lists. A card-only row has the module id when its header is known (the header name).
  const [selectedId, setSelectedId] = createSignal<string>();
  const filesId = (r: TransferRow) => {
    const id = r.id ?? (r.known ? r.name : undefined);
    return id && env.moduleFiles?.(id) ? id : undefined;
  };

  function moduleFiles(id: string): ModuleFileClient {
    return {
      list: () => app.backend.listModuleFiles(id),
      read: (name) => app.backend.readModuleFile(id, name),
      send: (name, bytes, progress) => app.backend.putModuleFile(id, name, bytes, progress),
      remove: (name) => app.backend.removeModuleFile(id, name),
    };
  }

  const { libraryOnly } = app.target;
  const localOnly = () => libraryOnly() || browsing() || !lastView();
  const lists = (
    <SplitPane id="transfer">
      <LibraryPane
        ctx={props.ctx}
        job={job}
        onEvent={onEvent}
        filesId={filesId}
        selectedId={selectedId}
        setSelectedId={setSelectedId}
        label={label}
        coreOnly={coreOnly}
        localOnly={localOnly}
      />
      <OnDevicePane
        ctx={props.ctx}
        pages={props.pages}
        job={job}
        onEvent={onEvent}
        filesId={filesId}
        selectedId={selectedId}
        setSelectedId={setSelectedId}
        label={label}
        coreOnly={coreOnly}
        localOnly={localOnly}
      />
    </SplitPane>
  );

  return (
    <>
      <Show when={offerInstall() !== undefined || offerBack() || offerRemove()}>
        <div classList={{ err: !offerKept(), kept: offerKept() }} role="status">
          <span class="msg">
            <Show
              when={offerInstall()}
              fallback={offerKept() ? 'The old system package is on the card.' : 'The old files are still on the card.'}
            >
              {(why) => (
                <>
                  {offerFailed() ? 'The new system package did not start last time.' : WHY[why()]}
                  <Show when={packages && !offerFailed()}> Install the system package.</Show>
                </>
              )}
            </Show>
            <Show when={offerRemove()}> After Remove Old Files, the old system package cannot be put back.</Show>
          </span>
          <Show when={offerBack()}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void putOldPackageBack()}
            >
              {warned() ? 'Go Back All the Same' : 'Put Old System Package Back'}
            </button>
          </Show>
          <Show when={packages && offerInstall()}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void installSystemPackage()}
            >
              Install System Package
            </button>
          </Show>
          <Show when={offerRemove()}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void removeOldFiles()}
            >
              Remove Old Files
            </button>
          </Show>
        </div>
      </Show>
      <Show when={flashNeeded()}>
        {(why) => (
          <div class="err" role="status">
            <span class="msg">{why()}</span>
            <Show when={props.onFlash}>
              <button type="button" class="act small" onClick={() => props.onFlash?.()}>
                Open Firmware Page
              </button>
            </Show>
          </div>
        )}
      </Show>
      {lists}
      <Show when={!localOnly() && !coreOnly() && selectedId()} keyed>
        {(id) => (
          <Show when={env.moduleFiles?.(id)}>
            {(spec) => (
              <ModuleFilesArea
                ctx={props.ctx}
                id={id}
                spec={spec()}
                files={moduleFiles(id)}
                refresh={lastView}
                prepareSend={async () => {
                  if (lastView()?.modules.find((row) => row.id === id)?.on_card === 'no') {
                    requireInstalled(await app.backend.install([id], () => {}, undefined, app.state.stopSignal()));
                  }
                }}
              />
            )}
          </Show>
        )}
      </Show>
    </>
  );
}
