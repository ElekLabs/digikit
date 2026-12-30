// The "On your computer" pane of Modules mode (ModulesMode.tsx): the modules of the library in their groups, Add, Remove and Install.
import { For, Show, createSignal, untrack, type JSX } from 'solid-js';
import CopyErrorButton from '../components/CopyErrorButton.tsx';
import Segmented, { type SegmentedOption } from '../components/Segmented.tsx';
import { formatBytes } from '../../src/modules/backend.ts';
import { ListRow, LocalPane, SelectAll, writing } from './TransferParts.tsx';
import { bootSelectionText } from '../../src/transfer/boot-selection.ts';
import { runLibrary } from '../../src/transfer/run-library.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';
import { ASSET_TEXT } from '../../src/assets/asset-status.ts';
import { createPaneSelect } from '../../src/transfer/pane-select.ts';
import {
  available,
  countLabel,
  DONE_ON_CARD,
  dependencyBadge,
  installModules,
  installServices,
  installOutcome,
  NothingInstalledError,
  notInstalled,
  localTags,
  installBytes,
  spaceError,
  rowKey,
  startProgress,
  type TransferRow,
} from '../../src/transfer/transfer-core.ts';
import { deviceNameOf, deviceNamesText } from '../../src/data/device-profiles.ts';
import type { ModulePaneProps } from './module-pane.ts';

export default function LibraryPane(props: ModulePaneProps): JSX.Element {
  // the parent's functions never change for the life of the pane
  const { busy, run, setError } = untrack(() => props.ctx);
  const job = untrack(() => props.job);
  const onEvent = untrack(() => props.onEvent);
  const coreOnly = untrack(() => props.coreOnly);
  const app = useTransferApp();
  const { env } = app;
  const transferBackend = app.backend;
  const assetFailure = () => {
    const status = app.env.assets.groups().app;
    return status.state === 'failed' ? `${ASSET_TEXT.app.failed}: see ${status.log}` : undefined;
  };
  const {
    browseDevice,
    browsing,
    lastView,
    libraryError,
    dropReplace,
    replaceAtBoot,
    setBrowseDevice,
    setLog,
    setProgress,
    setShowTests,
    setSourceId,
    setTicks,
    showTests,
    ticks,
  } = app.state;
  // while the app's files are being built the library read says nothing; the library is read again when they are there
  const libraryRead = () => (app.env.assets.groups().app.state === 'building' ? undefined : app.libraryReader.state());
  // only while the list shows nothing of the device being read
  const reading = () => {
    const read = libraryRead();
    if (read?.state !== 'reading') return false;
    const v = lastView();
    return !v || !!v.library_unknown || v.device !== read.device;
  };
  const readError = () => {
    const read = libraryRead();
    return read?.state === 'failed' ? read.error : undefined;
  };
  /** What the running job started here says it is doing (Adding x, waiting for the compiler). */
  const jobNote = (): string | undefined => {
    const { list } = app.jobs.jobs();
    const library = list.find((j) => j.group === 'library')?.detail;
    if (library || busy() !== 'Installing') return library;
    // the install's own steps are on the bar along the bottom
    const detail = list.find((j) => j.group === 'target')?.detail;
    return detail === app.state.progress()?.message ? undefined : detail;
  };
  let input: HTMLInputElement | undefined;
  // the switch the user turned on lasts as long as the pane; the one Replace turned on belongs to its selection (TransferState)
  const [userAtBoot, setUserAtBoot] = createSignal(false);
  const loadAtBoot = () => userAtBoot() || replaceAtBoot();
  const install = () => {
    const atBoot = loadAtBoot();
    return run('Installing', async () => {
      try {
        await installTicked(atBoot);
      } finally {
        dropReplace();
      }
    });
  };
  const installTicked = async (atBoot: boolean) => {
    const v = lastView();
    if (!v || coreOnly()) return;
    const refusal = spaceError(installBytes(v, ticks()), v.usage?.free ?? v.free_bytes);
    if (refusal) throw new Error(refusal);
    const modules = installModules(v, ticks());
    const services = installServices(v, ticks());
    setProgress(
      startProgress(
        modules,
        false,
        Object.fromEntries(v.modules.filter((r) => r.id).map((r) => [r.id as string, r.file_size])),
        services,
      ),
    );
    let done = DONE_ON_CARD;
    await job(
      async () => {
        const res = await transferBackend.install(
          modules,
          onEvent,
          (text) => {
            app.jobs.noteTo('target', text);
            app.state.jobProgress(undefined, text);
          },
          app.state.stopSignal(),
        );
        const out = installOutcome(res, DONE_ON_CARD);
        if ('nothing' in out) throw new NothingInstalledError(out.nothing);
        done = out.message;
        if (atBoot) {
          const left = new Set(notInstalled(res));
          const paths = v.modules
            .filter((r) => r.id && modules.includes(r.id) && !left.has(r.id))
            .map((r) => r.target_path!);
          if (paths.length) {
            const sel = await transferBackend.addToBootSelection(paths, onEvent);
            done = `${out.message} ${bootSelectionText(sel)}`;
            if (sel.failed.length) throw new Error(done);
          }
        }
      },
      () => done,
    );
    setTicks(new Set<string>());
  };
  // the site keeps added files in the list (to install from there); the desktop puts them on the card at once
  const addToList = () => env.library.addFiles?.bind(env.library);
  // The desktop and the site keep an added file in the library (local work: a `library` job, whatever the target does); without that, Add puts it on the card (a target job).
  const addFiles = (files: File[]) => {
    const add = addToList();
    const picked = (list: File[]) => list.filter((f) => (add ? /\.dkmod?$/i : /\.dkm$/i).test(f.name));
    const read = async (list: File[]) =>
      Promise.all(list.map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()) })));
    const refusal = add ? 'Only .dkm and .dkmod files can be added.' : 'Only .dkm files can be added.';
    if (add)
      return runLibrary(app, 'Adding', async (note) => {
        const list = picked(files);
        if (!list.length) throw new Error(refusal);
        return add(await read(list), note);
      });
    return run('Uploading', async () => {
      const list = picked(files);
      if (!list.length) {
        setError(refusal);
        return;
      }
      setLog(await transferBackend.add(await read(list)));
    });
  };

  /** The ticked library rows the user imported: the only ones Remove acts on (repository modules are not removable). */
  const removablePaths = () => {
    const v = lastView();
    const can = env.library.removable?.bind(env.library);
    return v && can
      ? v.modules
          .filter((r) => ticks().has(rowKey(r)) && can(r.entry ?? r.target_path!))
          .map((r) => r.entry ?? r.target_path!)
      : [];
  };
  const removeImported = () => {
    const paths = removablePaths();
    const remove = env.library.removeFiles?.bind(env.library);
    if (!paths.length || !remove) return;
    setTicks(new Set<string>());
    return runLibrary(app, paths.length === 1 ? 'Removing 1 module' : `Removing ${paths.length} modules`, () =>
      remove(paths),
    );
  };

  /** The Source link of a library row, where the site has the module's source. */
  const sourceAction = (r: TransferRow) => {
    const id = r.id;
    const src = env.source;
    return id && src?.files(id).length
      ? { label: 'Source', title: `Show the source of ${id}`, onClick: () => setSourceId(id) }
      : undefined;
  };
  const ticked = () => {
    const v = lastView();
    return v ? installModules(v, ticks()).length : 0;
  };
  /** The rows that the select-all box ticks: every visible library module. */
  const localKeys = () => {
    const v = lastView();
    return v ? available(v, showTests()).flatMap((g) => g.rows.filter((r) => r.id).map(rowKey)) : [];
  };
  // the same selection model as the Samples lists: click, Shift, Cmd or Ctrl, a marquee, Cmd+A, Esc (no folders here)
  const lsel = createPaneSelect({
    keys: localKeys,
    selected: ticks,
    set: setTicks,
    disabled: () => writing(busy()),
  });
  const browseOptions = (): SegmentedOption<string>[] =>
    (env.libraryDevices ?? []).map((d) => ({ id: d, label: deviceNameOf(d) }));

  return (
    <LocalPane
      title="Library"
      note="Modules digikit can install"
      onDrop={(f) => {
        if (addToList() || (!props.coreOnly() && !props.localOnly())) void addFiles(f);
      }}
      select={lsel}
      selectAll={
        <SelectAll
          label="Select all modules to install"
          keys={localKeys()}
          ticked={ticks()}
          disabled={!!busy()}
          onChange={setTicks}
        />
      }
      actions={
        <>
          <Show when={browsing()}>
            <Segmented
              label="Show modules for"
              options={browseOptions()}
              value={browseDevice()}
              onChange={(d) => {
                setBrowseDevice(d);
                void app.libraryReader.read(d);
              }}
            />
          </Show>
          <input
            ref={input}
            type="file"
            accept={addToList() ? '.dkm,.dkmod' : '.dkm'}
            multiple
            hidden
            onChange={(e) => {
              const files = Array.from(e.currentTarget.files ?? []);
              e.currentTarget.value = '';
              void addFiles(files);
            }}
          />
          <button
            type="button"
            class="act small"
            disabled={addToList() ? false : !!busy() || props.coreOnly() || props.localOnly()}
            title={
              addToList()
                ? 'Add module files from this computer, then install them.'
                : 'Install a module from outside the library.'
            }
            onClick={() => input?.click()}
          >
            {addToList() ? 'Import .dkm / .dkmod…' : 'Import .dkm…'}
          </button>
          <Show when={env.library.removeFiles}>
            <button
              type="button"
              class="act small"
              disabled={removablePaths().length === 0}
              title="Move the selected imported modules to the Trash. Repository modules stay."
              onClick={() => void removeImported()}
            >
              Remove
            </button>
          </Show>
          <span class="drop">or drop files</span>
          <Show when={lastView()?.modules.some((r) => r.test)}>
            <label class="tests toggle">
              <input
                type="checkbox"
                // oxlint-disable-next-line jsx-a11y/role-has-required-aria-props -- a native checkbox with role=switch carries its state in `checked`
                role="switch"
                checked={showTests()}
                onChange={(e) => setShowTests(e.currentTarget.checked)}
              />{' '}
              show test modules
            </label>
          </Show>
          <label class="tests toggle" title="After the upload, add to the boot selection, restart and verify.">
            <input
              type="checkbox"
              // oxlint-disable-next-line jsx-a11y/role-has-required-aria-props -- a native checkbox with role=switch carries its state in `checked`
              role="switch"
              checked={loadAtBoot()}
              onChange={(e) => {
                setUserAtBoot(e.currentTarget.checked);
                dropReplace();
              }}
            />{' '}
            load at boot
          </label>
          <button
            type="button"
            class="act primary"
            disabled={!!busy() || ticked() === 0 || props.localOnly()}
            title={
              browsing()
                ? `Connect a ${deviceNamesText('or')} running the digikit runtime to install`
                : ticked()
                  ? 'Build, upload and verify the selected modules.'
                  : 'Select a module to install.'
            }
            onClick={() => void install()}
          >
            {busy() === 'Installing' ? 'Installing…' : countLabel('Install', ticked())}
          </button>
        </>
      }
    >
      <Show when={app.env.assets.groups().app.state === 'building'}>
        <p class="empty">{ASSET_TEXT.app.building}</p>
      </Show>
      <Show when={jobNote()}>
        {(text) => (
          <p class="wait" role="status">
            <span>{text()}</span>
          </p>
        )}
      </Show>
      <Show when={reading()}>
        <p class="empty" role="status">
          Reading the library…
        </p>
      </Show>
      <For each={[libraryError(), readError(), assetFailure()].filter((t): t is string => !!t)}>
        {(text) => (
          <p class="err" role="alert">
            <span class="msg">{text}</span>
            <CopyErrorButton text={text} />
          </p>
        )}
      </For>
      <Show
        when={lastView()?.library_unknown ? undefined : lastView()}
        fallback={
          <Show when={!reading()}>
            <p class="empty">{busy() ? `${busy()}…` : 'No module list yet.'}</p>
          </Show>
        }
      >
        {(v) => (
          <>
            <For each={available(v(), showTests())}>
              {(g) => (
                <div class="group">
                  <h4>{g.group}</h4>
                  <Show
                    when={g.rows.length}
                    fallback={<p class="empty">{g.group === 'Effects' ? 'No run-time effects yet.' : 'None.'}</p>}
                  >
                    <ul class="rows">
                      <For each={g.rows}>
                        {(r) => (
                          <ListRow
                            rowKey={rowKey(r)}
                            selected={
                              ticks().has(rowKey(r)) || (!!props.filesId(r) && props.selectedId() === props.filesId(r))
                            }
                            onSelect={
                              r.id
                                ? (e) => {
                                    const f = props.filesId(r);
                                    if (f) props.setSelectedId(f);
                                    else {
                                      props.setSelectedId(undefined);
                                      lsel.click(rowKey(r), e);
                                    }
                                  }
                                : undefined
                            }
                            check={{
                              label: `Install ${props.label(r)}`,
                              checked: ticks().has(rowKey(r)),
                              disabled: writing(busy()),
                              onChange: () => lsel.tick(rowKey(r)),
                            }}
                            name={props.label(r)}
                            title={r.id!}
                            tags={localTags(r)}
                            dependencies={dependencyBadge(r.services, r.platform_requires)}
                            version={r.version ?? ''}
                            size={r.file_size ? formatBytes(r.file_size) : '—'}
                            action={sourceAction(r)}
                          />
                        )}
                      </For>
                    </ul>
                  </Show>
                </div>
              )}
            </For>
          </>
        )}
      </Show>
    </LocalPane>
  );
}
