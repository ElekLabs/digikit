// File selection, transfer and preview for one module data directory.
import { For, Show, createEffect, createSignal, on, onCleanup, type JSX } from 'solid-js';
import ModuleFilePreview, { previewError } from '../components/ModuleFilePreview.tsx';
import { errorLine, formatBytes } from '../../src/modules/backend.ts';
import { Button, SettingsGroup, SettingsList, StatusChip } from '@digi/module-ui/ui';
import { createConfirm, writing, type PageCtx } from './TransferParts.tsx';
import type { ModuleFilesSpec } from '../../src/transfer/env.ts';
import { createPaneSelect } from '../../src/transfer/pane-select.ts';
import { countLabel, deleteLabel } from '../../src/transfer/transfer-core.ts';
import './module-files.css';
import type { ModuleFileClient } from '@digi/module-ui';

const SENT_NOTE = "Select it in the device's MODULES menu. It loads at the next restart.";

interface Local {
  name: string;
  bytes: Uint8Array;
  error: string | undefined;
}

export default function ModuleFilesArea(props: {
  ctx: PageCtx;
  id: string;
  spec: ModuleFilesSpec;
  files: ModuleFileClient;
  refresh: () => unknown;
  prepareSend?: () => Promise<void>;
  settings?: (files: () => { name: string; size: number }[]) => JSX.Element;
}): JSX.Element {
  const { busy, run, setError } = props.ctx;
  let input: HTMLInputElement | undefined;
  const [local, setLocal] = createSignal<Local[]>([]);
  const [device, setDevice] = createSignal<{ name: string; size: number }[]>([]);
  const [lsel, setLsel] = createSignal<Set<string>>(new Set());
  const [dsel, setDsel] = createSignal<Set<string>>(new Set());
  const [shown, setShown] = createSignal<{ name: string; bytes: Uint8Array }>();
  const [note, setNote] = createSignal('');
  const confirm = createConfirm();
  // a list or read that finishes after the module or the view changed is dropped
  let listSeq = 0;
  let readSeq = 0;

  const accept = props.spec.ext.map((e) => `.${e}`).join(',');
  const wanted = (name: string) => props.spec.ext.some((e) => name.toLowerCase().endsWith(`.${e.toLowerCase()}`));

  let mounted = true;
  onCleanup(() => {
    mounted = false;
  });
  createEffect(
    on(props.refresh, async () => {
      const mine = ++listSeq;
      try {
        const files = await props.files.list();
        if (!mounted || mine !== listSeq) return;
        setDevice(files);
        setDsel((selected) => new Set(files.filter((file) => selected.has(file.name)).map((file) => file.name)));
      } catch (e) {
        if (!mounted || mine !== listSeq) return;
        setDevice([]);
        setDsel(new Set<string>());
        setError(errorLine(e));
      }
    }),
  );

  const addFiles = async (files: File[]) => {
    if (busy()) return;
    const picked = files.filter((f) => wanted(f.name));
    if (!picked.length) {
      setError(`Only ${props.spec.ext.map((e) => `.${e}`).join(', ')} files can be added.`);
      return;
    }
    const added: Local[] = await Promise.all(
      picked.map(async (f) => {
        const bytes = new Uint8Array(await f.arrayBuffer());
        return { name: f.name, bytes, error: previewError(props.spec.preview, bytes) };
      }),
    );
    if (!mounted) return;
    setLocal((cur) => [...cur.filter((c) => !added.some((a) => a.name === c.name)), ...added]);
    setShown({ name: added[0]!.name, bytes: added[0]!.bytes });
    setNote('');
  };

  const ticked = () => local().filter((l) => lsel().has(l.name));
  const canSend = () => ticked().length > 0 && ticked().every((l) => !l.error);
  const send = () =>
    run('Sending', async () => {
      const files = ticked();
      await props.prepareSend?.();
      for (const f of files) {
        setNote(`Sending ${f.name}…`);
        await props.files.send(f.name, f.bytes, (sent, total) =>
          setNote(`Sending ${f.name}… ${Math.round((100 * sent) / total)}%`),
        );
      }
      setNote(SENT_NOTE);
      setLsel(new Set<string>());
    });
  const removeSelected = () =>
    run('Deleting', async () => {
      for (const name of dsel()) await props.files.remove(name);
      setDsel(new Set<string>());
      setShown(undefined);
    });
  const showDevice = (name: string) => {
    const mine = ++readSeq;
    void props.files.read(name).then(
      (bytes) => {
        if (mounted && mine === readSeq) setShown({ name, bytes });
      },
      (e) => {
        if (mounted && mine === readSeq) setError(errorLine(e));
      },
    );
  };

  const lpane = createPaneSelect({
    keys: () => local().map((l) => l.name),
    selected: lsel,
    set: setLsel,
    disabled: () => writing(busy()),
  });
  const dpane = createPaneSelect({
    keys: () => device().map((d) => d.name),
    selected: dsel,
    set: (next) => {
      setDsel(next);
      confirm.stop();
    },
    disabled: () => writing(busy()),
  });

  const [over, setOver] = createSignal(false);
  const sizeText = (bytes: number) => formatBytes(bytes);
  const row = (r: {
    key: string;
    selected: boolean;
    label: string;
    checked: boolean;
    disabled: boolean;
    onSelect: () => void;
    onCheck: () => void;
    name: string;
    title?: string;
    size: string;
    invalid?: string;
  }) => (
    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- a click anywhere on the row selects; the keyboard uses the row's checkbox
    <li class="mf-row" classList={{ sel: r.selected }} data-key={r.key} onClick={r.onSelect}>
      <input
        type="checkbox"
        aria-label={r.label}
        checked={r.checked}
        disabled={r.disabled}
        onClick={(e) => e.stopPropagation()}
        onChange={r.onCheck}
      />
      <span class="mf-name" title={r.title}>
        {r.name}
      </span>
      <Show when={r.invalid}>
        <span title={r.invalid}>
          <StatusChip tone="warn">invalid</StatusChip>
        </span>
      </Show>
      <span class="mf-size">{r.size}</span>
    </li>
  );

  return (
    <div class="mf-area">
      {props.settings?.(device)}
      <h3 class="mf-heading">{props.spec.label}</h3>
      <div class="mf-cols">
        <div
          class="mf-col"
          classList={{ over: over() }}
          onDragOver={(e) => {
            if (!e.dataTransfer?.types.includes('Files')) return;
            e.preventDefault();
            setOver(true);
          }}
          onDragLeave={() => setOver(false)}
          onDrop={(e) => {
            if (!e.dataTransfer?.types.includes('Files')) return;
            e.preventDefault();
            setOver(false);
            void addFiles(Array.from(e.dataTransfer.files));
          }}
        >
          <SettingsGroup
            title="On your computer"
            footer={
              <>
                <input
                  ref={input}
                  type="file"
                  accept={accept}
                  multiple
                  hidden
                  onChange={(e) => {
                    const files = Array.from(e.currentTarget.files ?? []);
                    e.currentTarget.value = '';
                    void addFiles(files);
                  }}
                />
                <span class="mf-drop">or drop files</span>
                <Button disabled={!!busy()} onClick={() => input?.click()}>
                  Choose…
                </Button>
                <Button
                  variant="primary"
                  disabled={!!busy() || !canSend()}
                  title={canSend() ? 'Send the selected files to the device' : 'Select a valid file to send'}
                  onClick={() => void send()}
                >
                  {busy() === 'Sending' ? 'Sending…' : countLabel('Send', ticked().length)}
                </Button>
              </>
            }
          >
            <SettingsList class="mf-rows">
              <For each={local()} fallback={<li class="mf-empty">No files chosen.</li>}>
                {(l) =>
                  row({
                    key: l.name,
                    selected: lsel().has(l.name),
                    label: `Send ${l.name}`,
                    checked: lsel().has(l.name),
                    disabled: writing(busy()),
                    onSelect: () => {
                      lpane.tick(l.name);
                      setShown({ name: l.name, bytes: l.bytes });
                    },
                    onCheck: () => lpane.tick(l.name),
                    name: l.name,
                    size: sizeText(l.bytes.length),
                    invalid: l.error,
                  })
                }
              </For>
            </SettingsList>
          </SettingsGroup>
        </div>
        <div class="mf-col">
          <SettingsGroup
            title="On device"
            footer={
              <Button
                variant={confirm.confirming() ? 'danger' : 'default'}
                disabled={!!busy() || dsel().size === 0}
                title={dsel().size ? 'Delete the selected files from the device' : 'Select the rows to delete.'}
                onClick={() => confirm.click(() => void removeSelected())}
              >
                {busy() === 'Deleting' ? 'Deleting…' : deleteLabel(dsel().size, confirm.confirming())}
              </Button>
            }
          >
            <SettingsList class="mf-rows">
              <For each={device()} fallback={<li class="mf-empty">The device holds no files of this module.</li>}>
                {(d) =>
                  row({
                    key: d.name,
                    selected: dsel().has(d.name),
                    label: `Delete ${d.name}`,
                    checked: dsel().has(d.name),
                    disabled: writing(busy()),
                    onSelect: () => {
                      dpane.tick(d.name);
                      showDevice(d.name);
                    },
                    onCheck: () => dpane.tick(d.name),
                    name: d.name,
                    title: `data/${props.id}/${d.name}`,
                    size: sizeText(d.size),
                  })
                }
              </For>
            </SettingsList>
          </SettingsGroup>
        </div>
      </div>
      <Show when={note()}>
        <p class="mf-note">{note()}</p>
      </Show>
      <Show when={shown()}>
        {(f) => (
          <>
            <p class="mf-note">{f().name}</p>
            <ModuleFilePreview preview={props.spec.preview} bytes={f().bytes} />
          </>
        )}
      </Show>
    </div>
  );
}
