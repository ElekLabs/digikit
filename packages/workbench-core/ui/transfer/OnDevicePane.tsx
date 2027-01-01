// The "On device" pane of Modules mode (ModulesMode.tsx): what the card holds, its live Load, Unload and Reload, Delete and Restart.
import { cardUpdateLines } from '../../src/card/update.ts';
import { restartLines } from '../../src/card/restart.ts';
import WaitNotice from './WaitNotice.tsx';
import { For, Show, createMemo, untrack, type JSX } from 'solid-js';
import CopyErrorButton from '../components/CopyErrorButton.tsx';
import { formatBytes } from '../../src/modules/backend.ts';
import {
  ListRow,
  type DependencyItem,
  DevicePane,
  SelectAll,
  createConfirm,
  DeleteButton,
  writing,
  type ChipStatus,
} from './TransferParts.tsx';
import { pageOpenActions, type ModulePageLinks } from '../../src/module-ui/page-open-action.ts';
import { bootSelectionText } from '../../src/transfer/boot-selection.ts';
import {
  LIVE_LABEL,
  liveActions,
  liveResult,
  refusalNamesOf,
  serviceAction,
  type LiveOp,
} from '../../src/transfer/live-ops.ts';
import {
  NOT_IN_LIBRARY,
  NOT_IN_LIBRARY_NOTE,
  devicePath,
  outOfDateText,
  portLine,
  unusedServices,
  unusedServicesText,
} from '../../src/transfer/pane-groups.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';
import { outOfDate } from '../../src/modules/stale-modules.ts';
import { createPaneSelect } from '../../src/transfer/pane-select.ts';
import {
  deleteDoneText,
  deletePaths,
  dependencyBadge,
  dependencyItems,
  deviceGroups,
  deviceTags,
  endStatus,
  rowStatus,
  startProgress,
  type TransferRow,
} from '../../src/transfer/transfer-core.ts';
import { deviceNamesText } from '../../src/data/device-profiles.ts';
import type { ModulePaneProps } from './module-pane.ts';

export default function OnDevicePane(props: ModulePaneProps & { pages?: ModulePageLinks }): JSX.Element {
  // the parent's functions never change for the life of the pane
  const { busy, run } = untrack(() => props.ctx);
  const job = untrack(() => props.job);
  const onEvent = untrack(() => props.onEvent);
  const app = useTransferApp();
  const { env } = app;
  const transferBackend = app.backend;
  const {
    browsing,
    delTicks,
    lastView,
    liveResults,
    setLiveResults,
    progress,
    readingAfterJob,
    setDelTicks,
    setLog,
    setProgress,
    setVerified,
    tickForReplace,
    verified,
  } = app.state;
  const restart = () =>
    run('Restarting', async () => {
      setProgress(startProgress([], true));
      setLog([]);
      try {
        await transferBackend.restart(onEvent);
      } catch (e) {
        const p = progress();
        if (p) setProgress({ ...p, message: endStatus(e) });
        throw e;
      }
      setVerified({});
    });
  /** Only service files are out of date: there is nothing to select, so the card step runs. Install does them too. */
  const replaceServices = () =>
    run('Replacing', async () => {
      const where = app.target.target().kind === 'emulator' ? 'emulator' : 'device';
      let lines: string[] = [];
      await job(
        async () => {
          const done = await transferBackend.updateCardFiles(undefined, onEvent, where);
          lines = [...cardUpdateLines(done), ...restartLines(done.restartDue)];
        },
        () => lines.join(' '),
      );
      setLog(lines);
    });
  /** What the device read is waiting for, shown under the buttons. */
  const readNote = (): string | undefined => {
    const { target, libraryOnly } = app.target;
    if (busy() !== 'Reading' || libraryOnly() || target().kind === 'none') return undefined;
    const v = lastView();
    if (v && !browsing()) return v.facts_pending && !v.read_error ? 'Reading the device…' : undefined;
    return target().kind === 'emulator' ? 'Waiting for the emulator to start…' : 'Waiting for the device…';
  };

  const confirm = createConfirm();
  const nDelete = () => {
    const v = lastView();
    return v ? deletePaths(v, delTicks()).length : 0;
  };
  /** The confirm text when a service or port file is ticked and the needs of some card files are unknown, else ''. */
  const uncheckedConfirm = () => {
    const v = lastView();
    const system = v?.incomplete_card_needs && deletePaths(v, delTicks()).some((p) => /\.(dks|dkport)$/.test(p));
    return system ? `Some module needs unknown. Confirm delete (${nDelete()})` : '';
  };
  const removeSelected = () =>
    run('Deleting', async () => {
      const v = lastView();
      if (!v) return;
      const paths = deletePaths(v, delTicks());
      setProgress(startProgress(paths, false));
      await job(
        () => transferBackend.remove(paths, onEvent),
        () => deleteDoneText(v, paths),
      );
      setDelTicks(new Set<string>());
    });
  // the same groups as "On your computer", plus "Not in library"
  const deviceGroupRows = createMemo(() => {
    const v = lastView();
    return v ? deviceGroups(v, progress(), busy() === 'Installing') : [];
  });
  /** The rows that the select-all box ticks: every file of the device that can be deleted. */
  const deviceKeys = () =>
    deviceGroupRows()
      .flatMap((g) => g.rows)
      .flatMap((r) => r.card_path ?? []);
  const old = createMemo(() => {
    const v = lastView();
    return v ? outOfDate(v) : { replace: [], kept: 0, notInLibrary: 0 };
  });
  const unused = createMemo(() => {
    const v = lastView();
    return v ? unusedServices(v) : { paths: [], verified: true };
  });
  const port = createMemo(() => {
    const v = lastView();
    return v ? portLine(v) : undefined;
  });
  /** The platform modules the manifest of the module at `path` requires: what an E_IMPORT of its live change names. */
  const platformRequiresOf = (path: string): readonly string[] =>
    lastView()?.modules.find((r) => r.card_path === path)?.platform_requires ?? [];
  /** One live change of a module or service file on the card: one click, no confirm; the result stays on the row, then the card is read again. */
  const live = (op: LiveOp, path: string) =>
    run(`${LIVE_LABEL[op]}ing`, async () => {
      const out = await transferBackend.live(op, [path]);
      setLiveResults({
        ...liveResults(),
        [path]: liveResult(op, path, out, platformRequiresOf(path), refusalNamesOf(lastView())),
      });
    });
  /** Add one module to the boot selection (the old entries stay), restart and report what loaded: for a Load that needs a boot. */
  const addToBoot = (paths: string[]) =>
    run('Restarting', async () => {
      setProgress(startProgress([], true));
      setLog([]);
      try {
        const r = await transferBackend.addToBootSelection(paths, onEvent);
        setLog([bootSelectionText(r)]);
        if (r.failed.length) throw new Error(bootSelectionText(r));
      } catch (e) {
        const p = progress();
        if (p) setProgress({ ...p, message: endStatus(e) });
        throw e;
      }
      setLiveResults({});
      setVerified({});
    });
  const bootAction = (path: string) => ({
    label: 'Add to boot selection and restart',
    title: 'Add to the boot selection, restart and verify.',
    disabled: !!busy(),
    onClick: () => void addToBoot([path]),
  });
  const rowActions = (op: LiveOp, path: string) => ({
    label: LIVE_LABEL[op],
    title:
      op === 'reload'
        ? 'Load the file again without a restart.'
        : op === 'unload'
          ? 'Unload the module. Its file stays on the card.'
          : 'Load the module without a restart.',
    disabled: !!busy(),
    onClick: () => void live(op, path),
  });
  /** The popover lines of a module on the card: each service, with its Reload and the last result. */
  const cardDependencies = (r: TransferRow) => {
    const badge = dependencyBadge(r.card_services, r.platform_requires);
    if (!badge) return undefined;
    const items: DependencyItem[] = dependencyItems(r.card_services, r.platform_requires).map((it, i) => {
      const sv = (r.card_services ?? [])[i];
      const act = sv && serviceAction(sv);
      return {
        line: it.line,
        ...(act
          ? {
              action: {
                ...rowActions(act.op, act.path),
                title: `Reload the ${sv.label} file on the card`,
              },
            }
          : {}),
        ...(act && liveResults()[act.path] ? { result: liveResults()[act.path] } : {}),
      };
    });
    return { ...badge, items };
  };
  const dsel = createPaneSelect({
    keys: deviceKeys,
    selected: delTicks,
    set: (next) => {
      setDelTicks(next);
      confirm.stop();
    },
    disabled: () => writing(busy()),
  });
  const status = (r: TransferRow): ChipStatus | undefined => {
    // a delete step names the card file, an install step the target path
    const at = (path: string | undefined) => (path ? rowStatus(progress(), verified(), path) : undefined);
    const st = at(r.card_path) ?? at(r.target_path);
    return st?.kind === 'uploading' ? { kind: 'uploading', sent: st.sent, bytes: st.bytes } : st;
  };

  /** `service` or `module` while an install with services runs (the column is empty otherwise). */
  const phase = (r: TransferRow): string | undefined => {
    const steps = progress()?.modules ?? [];
    if (!steps.some((m) => m.kind === 'service')) return undefined;
    const step = steps.find((m) => m.path === r.card_path || m.path === r.target_path);
    return step?.kind ?? (devicePath(r).endsWith('.dks') ? 'service' : 'module');
  };

  return (
    <Show when={!env.targets.inHeader || !props.localOnly()} fallback={<section class="col" aria-label="On device" />}>
      <DevicePane
        ctx={props.ctx}
        title="On device"
        note={
          <Show when={lastView()}>
            <Show when={port()}>
              {(pl) => (
                <p
                  class="unused-services port-line"
                  classList={{ ok: pl().state === 'ok' }}
                  role="status"
                  title="The port file lets services run on this firmware."
                >
                  <span>{pl().text}</span>
                  <Show when={pl().stale.length}>
                    <button
                      type="button"
                      class="rowlink"
                      disabled={writing(busy())}
                      title="Select the port files of other firmware for Delete."
                      onClick={() => {
                        setDelTicks(new Set(pl().stale));
                        confirm.stop();
                      }}
                    >
                      Select for Delete
                    </button>
                  </Show>
                </p>
              )}
            </Show>
          </Show>
        }
        working={readNote()}
        status={<WaitNotice active={!!busy()} cancel={busy() !== 'Installing' && !readingAfterJob()} />}
        select={dsel}
        selectAll={
          <SelectAll
            label="Select all files to delete"
            keys={deviceKeys()}
            ticked={delTicks()}
            disabled={!!busy()}
            onChange={(next) => {
              setDelTicks(next);
              confirm.stop();
            }}
          />
        }
        actions={
          <>
            <DeleteButton
              n={browsing() || props.coreOnly() ? 0 : nDelete()}
              busy={busy()}
              confirming={confirm.confirming()}
              confirmLabel={uncheckedConfirm()}
              title="Delete selected files. Loaded modules stay until restart."
              onClick={() => confirm.click(() => void removeSelected())}
            />
            <button
              type="button"
              class="act"
              disabled={!!busy() || !lastView() || browsing() || props.coreOnly()}
              title="Restart the device. It loads the modules selected in its MODULES menu."
              onClick={() => void restart()}
            >
              {busy() === 'Restarting' ? 'Restarting…' : 'Restart'}
            </button>
          </>
        }
      >
        <Show when={lastView()?.read_error}>
          {(text) => (
            <p class="err" role="alert">
              <span class="msg">{text()}</span>
              <CopyErrorButton text={text()} />
              <button
                type="button"
                class="act small"
                disabled={!!busy()}
                onClick={() => {
                  app.state.setHalted(false);
                  void run('Reading', async () => {});
                }}
              >
                Try Again
              </button>
            </p>
          )}
        </Show>
        <Show when={lastView()}>
          <Show when={outOfDateText(old())}>
            {(text) => (
              <p class="unused-services" role="status">
                <span>{text()}</span>
                <button
                  type="button"
                  class="rowlink"
                  disabled={
                    !!busy() ||
                    props.coreOnly() ||
                    props.localOnly() ||
                    old().replace.length + (old().services?.length ?? 0) === 0
                  }
                  title={old().replace.length ? 'Select them in the Library, then press Install.' : 'Write them now.'}
                  onClick={() => (old().replace.length ? tickForReplace(old().replace) : void replaceServices())}
                >
                  Replace
                </button>
              </p>
            )}
          </Show>
          <Show when={unused().paths.length}>
            <p class="unused-services" role="status">
              <span>{unusedServicesText(unused())}</span>
              <button
                type="button"
                class="rowlink"
                disabled={writing(busy())}
                title="Select these files for Delete."
                onClick={() => {
                  setDelTicks(new Set(unused().paths));
                  confirm.stop();
                }}
              >
                Select for Delete
              </button>
            </p>
          </Show>
          <Show
            when={deviceGroupRows().length}
            fallback={
              <p class="empty">
                {browsing()
                  ? `Connect a ${deviceNamesText('or')} to see what is on it.`
                  : 'The device holds no modules.'}
              </p>
            }
          >
            <For each={deviceGroupRows()}>
              {(g) => (
                <div class="group">
                  <h4>{g.group}</h4>
                  <Show when={g.group === NOT_IN_LIBRARY}>
                    <p class="group-note">{NOT_IN_LIBRARY_NOTE}</p>
                  </Show>
                  <ul class="rows">
                    <For each={g.rows}>
                      {(r) => (
                        <ListRow
                          rowKey={r.card_path}
                          selected={
                            delTicks().has(r.card_path!) ||
                            (!!props.filesId(r) && props.selectedId() === props.filesId(r))
                          }
                          onSelect={
                            !r.card_path
                              ? undefined
                              : (e) => {
                                  const f = props.filesId(r);
                                  if (f) props.setSelectedId(f);
                                  else {
                                    props.setSelectedId(undefined);
                                    dsel.click(r.card_path!, e);
                                  }
                                }
                          }
                          check={
                            !r.card_path
                              ? undefined
                              : {
                                  label: `Delete ${props.label(r)}`,
                                  checked: delTicks().has(r.card_path),
                                  disabled: writing(busy()),
                                  onChange: () => dsel.tick(r.card_path!),
                                }
                          }
                          name={props.label(r)}
                          title={devicePath(r)}
                          tags={deviceTags(r, lastView()?.capacity)}
                          dependencies={cardDependencies(r)}
                          live={{
                            actions: [
                              ...liveActions(r).map((op) => rowActions(op, r.card_path!)),
                              ...(liveResults()[r.card_path!]?.needsBoot ? [bootAction(r.card_path!)] : []),
                              ...pageOpenActions(r, props.pages),
                            ],
                            result: liveResults()[r.card_path!],
                          }}
                          version={r.version ?? ''}
                          size={formatBytes(r.card_size ?? r.file_size)}
                          status={status(r)}
                          phase={phase(r)}
                        />
                      )}
                    </For>
                  </ul>
                </div>
              )}
            </For>
          </Show>
        </Show>
      </DevicePane>
    </Show>
  );
}
