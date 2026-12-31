// Transfer page, Modules mode. On your computer: the modules of the library (the repository's, listed from their manifests, and the imported ones) in their groups, and "Add .dkm" or a drop for a module from outside it. On device: what the card holds. The page speaks the
// upload protocol itself, in TypeScript (packages/workbench-core/src/modules), over the selected target; no process is started. Install compiles the ticked source
// modules for the device (the bundled WebAssembly compiler), then uploads and verifies each ticked module on the card; that is all. The device's selection is the device's own: the user selects the module
// in MODULES on the device, then applies and restarts there. Restart only restarts the device and reports what loaded. Delete removes the
// ticked files from the card; a loaded module stays loaded until the restart.
import { Show, createResource, createSignal, type JSX } from 'solid-js';
import { type PageCtx } from './TransferParts.tsx';
import type { ModulePageLinks } from '../../src/module-ui/page-open-action.ts';
import { createPackageBackup } from '../../src/firmware/package-backup.ts';
import { FlashNeededError, restorePackage, updatePackage } from '../../src/firmware/package-update.ts';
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

/** `pages`: the sidebar pages of loaded modules (a loaded row with a page gets Open). `onFlash`: the firmware page. */
export default function ModulesMode(props: {
  ctx: PageCtx;
  pages?: ModulePageLinks;
  onFlash?: () => void;
}): JSX.Element {
  const { busy, run } = props.ctx;
  const app = useTransferApp();
  const { env } = app;
  const { browsing, lastView, jobProgress, progress, setLog, setProgress, setVerified, verified } = app.state;
  const coreOnly = () => lastView()?.coreOnly === true && !browsing();
  const update = env.extras?.systemUpdate;
  const backup = update && createPackageBackup(update.backup);
  const emulatorBusy = () => app.target.target().kind === 'emulator' && app.jobs.busy('emulator');
  // read again after each listing of the card: the offer follows what the card holds
  const [offer] = createResource(
    () => (browsing() ? undefined : lastView()),
    async () => {
      if (!update || !backup) return undefined;
      return app.backend.packageOffer(await update.package(), backup).catch(() => undefined);
    },
  );
  const offerInstall = () => coreOnly() || (!browsing() && settled(offer)?.install === true);
  const offerBack = () => coreOnly() && settled(offer)?.back === true;
  /** Why the last install asked for a flash. */
  const [flashNeeded, setFlashNeeded] = createSignal<string>();

  /** A job on the selected target that restarts it for a system package; on the emulator it is an emulator job. */
  const packageJob = (
    what: string,
    work: (on: {
      binding: ReturnType<typeof app.target.bindSession>;
      where: 'device' | 'emulator';
      signal: AbortSignal;
    }) => Promise<string[]>,
  ) =>
    run(what, async () => {
      setLog([]);
      setProgress(undefined);
      setFlashNeeded(undefined);
      const binding = app.target.bindSession();
      const where = binding.target.kind === 'emulator' ? 'emulator' : 'device';
      let lines: string[] = [];
      const go = async () => {
        const controller = new AbortController();
        const unbind = binding.beforeLeave(async () => controller.abort());
        try {
          lines = await work({ binding, where, signal: controller.signal });
        } finally {
          unbind();
        }
      };
      if (where === 'emulator') await app.jobs.runJob(what, { group: 'emulator' }, go);
      else await go();
      setLog(lines);
    });

  // `repair` is for a target with no module support; with the old package running it is a plain install
  const installSystemPackage = (repair: boolean) =>
    packageJob('Installing system package', async ({ binding, where, signal }) => {
      if (!update || !backup) return [];
      const pkg = await update.package();
      try {
        const done = await updatePackage({
          session: await binding.session(),
          pkg,
          backup,
          repair,
          updateCardFiles: (replacing) => {
            const note = (text: string) => jobProgress(undefined, text);
            const onEvent = (e: TransferEvent) => note(eventText(e));
            return app.backend.updateCardFiles(pkg, onEvent, where, note, signal, replacing);
          },
          check: binding.check,
          signal,
          progress: jobProgress,
        });
        return [...done.lines, 'System package verified and active.'];
      } catch (e) {
        if (!(e instanceof FlashNeededError)) throw e;
        setFlashNeeded(e.message);
        return [e.message];
      }
    });

  const putOldPackageBack = () =>
    packageJob('Putting the old package back', async ({ binding, signal }) => {
      if (!backup) return [];
      await restorePackage({
        session: await binding.session(),
        reader: await app.backend.headerReader(),
        backup,
        check: binding.check,
        signal,
        progress: jobProgress,
      });
      return ['The old system package is active again.'];
    });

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
      <Show when={offerInstall()}>
        <div class="err" role="status">
          <span class="msg">
            {coreOnly() ? 'Module support not found.' : 'The system package on the card is not current.'}
            <Show when={update}> Install the system package.</Show>
          </span>
          <Show when={update}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void installSystemPackage(coreOnly())}
            >
              Install System Package
            </button>
          </Show>
          <Show when={offerBack()}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void putOldPackageBack()}
            >
              Put Old Package Back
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
