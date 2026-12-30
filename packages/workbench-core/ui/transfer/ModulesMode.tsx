// Transfer page, Modules mode. On your computer: the modules of the library (the repository's, listed from their manifests, and the imported ones) in their groups, and "Add .dkm" or a drop for a module from outside it. On device: what the card holds. The page speaks the
// upload protocol itself, in TypeScript (packages/workbench-core/src/modules), over the selected target; no process is started. Install compiles the ticked source
// modules for the device (the bundled WebAssembly compiler), then uploads and verifies each ticked module on the card; that is all. The device's selection is the device's own: the user selects the module
// in MODULES on the device, then applies and restarts there. Restart only restarts the device and reports what loaded. Delete removes the
// ticked files from the card; a loaded module stays loaded until the restart.
import { Show, createResource, createSignal, type JSX } from 'solid-js';
import { type PageCtx } from './TransferParts.tsx';
import type { ModulePageLinks } from '../../src/module-ui/page-open-action.ts';
import { activateSystemPackage } from '../../src/runtime/activate-system-package.ts';
import { cardUpdateLines } from '../../src/firmware/card-update.ts';
import { CardFilesError } from '../../src/firmware/provisioner.ts';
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

/** `pages`: the sidebar pages of loaded modules (a loaded row with a page gets Open). */
export default function ModulesMode(props: { ctx: PageCtx; pages?: ModulePageLinks }): JSX.Element {
  const { busy, run } = props.ctx;
  const app = useTransferApp();
  const { env } = app;
  const { browsing, lastView, jobProgress, progress, setLog, setProgress, setVerified, verified } = app.state;
  const coreOnly = () => lastView()?.coreOnly === true && !browsing();
  const systemPackage = env.extras?.systemPackage;
  // read again after each listing of the card: the offer follows what the card holds
  const [outdated] = createResource(
    () => (browsing() ? undefined : lastView()),
    async () => (systemPackage ? app.backend.packageNotCurrent(await systemPackage()).catch(() => false) : false),
  );
  const offerPackage = () => coreOnly() || (!browsing() && settled(outdated) === true);
  const emulatorBusy = () => app.target.target().kind === 'emulator' && app.jobs.busy('emulator');

  // `repair` is for a target with no module support; with the old package running it is a plain install
  const installSystemPackage = (repair: boolean) =>
    run('Installing system package', async () => {
      if (!systemPackage) return;
      setLog([]);
      setProgress(undefined);
      const binding = app.target.bindSession();
      let lines: string[] = [];
      const install = async () => {
        const pkg = await systemPackage();
        const controller = new AbortController();
        const unbind = binding.beforeLeave(async () => controller.abort());
        try {
          await activateSystemPackage(await binding.session(), pkg, {
            repair,
            beforeWrite: async () => {
              const where = binding.target.kind === 'emulator' ? 'emulator' : 'device';
              const note = (text: string) => jobProgress(undefined, text);
              const onEvent = (e: TransferEvent) => note(eventText(e));
              try {
                const done = await app.backend.updateCardFiles(pkg, onEvent, where, note, controller.signal);
                lines = cardUpdateLines(done);
              } catch (e) {
                throw new CardFilesError(e);
              }
            },
            check: binding.check,
            signal: controller.signal,
            progress: jobProgress,
          });
        } finally {
          unbind();
        }
      };
      if (binding.target.kind === 'emulator')
        await app.jobs.runJob('Installing system package', { group: 'emulator' }, install);
      else await install();
      const failed = await app.backend.notLoaded(binding.target.kind === 'emulator' ? 'emulator' : 'device');
      setLog([...lines, 'System package verified and active.', ...(failed ? [failed] : [])]);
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
      <Show when={offerPackage()}>
        <div class="err" role="status">
          <span class="msg">
            {coreOnly() ? 'Module support not found.' : 'The system package on the card is not current.'}
            <Show when={systemPackage}> Install the system package.</Show>
          </span>
          <Show when={systemPackage}>
            <button
              type="button"
              class="act small"
              disabled={!!busy() || emulatorBusy()}
              onClick={() => void installSystemPackage(coreOnly())}
            >
              Install System Package
            </button>
          </Show>
        </div>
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
