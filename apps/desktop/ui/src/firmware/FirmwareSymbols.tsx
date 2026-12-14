import { For, Show, createMemo, createResource, createSignal } from 'solid-js';
import {
  Button,
  ErrorLine,
  SettingRow,
  SettingsGroup,
  SettingsList,
  SettingsMessage,
  StatusChip,
} from '@digi/module-ui/ui';
import FilePath from '@digi/workbench-core/ui/components/FilePath.tsx';
import { copyToClipboard } from '@digi/workbench-core/clipboard.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import type { FirmwareProfile, ProfileSymbolKind, SymbolsHost } from '@digi/workbench-core/host/host.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { explainError, symbolFileState } from '../settings/symbol-file-state';
import './firmware-symbols.css';

type SourceKind = Parameters<SymbolsHost['choose']>[0];

const kinds: { kind: SourceKind; label: string }[] = [
  { kind: 'cf', label: 'ColdFire database' },
  { kind: 'sharc', label: 'SHARC database' },
  { kind: 'map', label: 'Symbol map' },
];

const profileKinds: { kind: ProfileSymbolKind; label: string }[] = [
  { kind: 'cf', label: 'ColdFire database' },
  { kind: 'sharc', label: 'SHARC database' },
  { kind: 'catalog', label: 'SHARC catalog' },
];

const errorMessage = (error: unknown) => (error instanceof Error ? error.message : String(error));

export default function FirmwareSymbols(props: {
  shown: boolean;
  symbols: SymbolsHost;
  source?: TargetBinding;
  imageRevision?: unknown;
  imageFor(source: TargetBinding): Promise<string | undefined>;
  targetName: string;
  platform: Platform;
  /** Shows a path in the file manager; no action when the host has none. */
  reveal?(path: string): Promise<void>;
  openCatalog?(sha256: string): void;
}) {
  const [working, setWorking] = createSignal(false);
  const [actionError, setActionError] = createSignal('');
  const [refreshCount, setRefreshCount] = createSignal(0);
  const [sources, { refetch }] = createResource(
    () => props.shown,
    async () => {
      try {
        const [files, profiles] = await Promise.all([props.symbols.list(), props.symbols.profiles?.() ?? []]);
        return { files, profiles, error: '' };
      } catch (error) {
        return { files: [], profiles: [], error: errorMessage(error) };
      }
    },
  );
  const imageRequest = createMemo(() => {
    const source = props.source;
    if (!props.shown || !source || source.target.kind === 'none') return;
    return { source, revision: props.imageRevision, refresh: refreshCount() };
  });
  const [image] = createResource(imageRequest, async (request) => {
    try {
      return { request, sha256: (await props.imageFor(request.source))?.toLowerCase() };
    } catch {
      return { request };
    }
  });
  const activeHash = () => {
    const current = settled(image);
    return current?.request === imageRequest() ? current?.sha256 : undefined;
  };
  const busy = () => working() || sources.loading;
  const extraSources = () => {
    const managed = new Set(settled(sources)?.profiles.map(({ sha256 }) => sha256));
    return (
      settled(sources)?.files.filter(
        (file) => file.kind === 'map' || !file.images.length || file.images.some(({ sha256 }) => !managed.has(sha256)),
      ) ?? []
    );
  };
  const matched = () =>
    settled(sources)?.profiles.some(
      ({ sha256, sources }) => sha256 === activeHash() && Object.values(sources).some((row) => !row.error),
    ) ||
    extraSources().some(
      (source) => !source.error && source.images.some((entry) => entry.sha256.toLowerCase() === activeHash()),
    );
  const imageStatus = () => {
    if (imageRequest() && image.loading) return 'Identifying firmware…';
    if (!activeHash()) return 'Firmware image unidentified';
    if (sources.loading && !settled(sources)) return 'Reading sources…';
    if (settled(sources)?.error) return 'Firmware identified';
    return matched() ? 'Matching symbols available' : 'No matching symbols';
  };

  async function run(action: () => Promise<void>) {
    if (busy()) return;
    setWorking(true);
    setActionError('');
    try {
      await action();
    } catch (error) {
      setActionError(errorMessage(error));
    } finally {
      if (props.shown) await refetch();
      setWorking(false);
    }
  }

  async function refresh() {
    setRefreshCount((count) => count + 1);
    await props.symbols.refresh();
  }

  return (
    <div class="firmware-symbols" hidden={!props.shown}>
      <SettingsGroup
        id="settings-symbols"
        title="Symbols"
        note="digikit selects these files by the firmware hash of the target or recording."
        footer={
          <>
            <For each={kinds}>
              {({ kind, label }) => (
                <Show when={kind === 'map' || !props.symbols.profiles}>
                  <Button disabled={busy()} onClick={() => void run(() => props.symbols.choose(kind))}>
                    Add {label}…
                  </Button>
                </Show>
              )}
            </For>
            <Button disabled={busy()} onClick={() => void run(refresh)}>
              Refresh Sources
            </Button>
          </>
        }
      >
        <SettingRow as="div" label={`${props.targetName} · ${imageStatus()}`}>
          <Show when={activeHash()}>{(hash) => <HashButton hash={hash()} />}</Show>
        </SettingRow>
        <Show when={actionError() || settled(sources)?.error}>
          <SettingsMessage>
            <ErrorLine
              message="The symbol sources could not be read."
              detail={actionError() || settled(sources)?.error}
            />
          </SettingsMessage>
        </Show>
        <Show when={sources.loading && !settled(sources)}>
          <SettingsMessage role="status">Reading sources…</SettingsMessage>
        </Show>
        <Show when={!props.symbols.profiles && settled(sources) && !settled(sources)?.error && !extraSources().length}>
          <SettingsMessage>No symbol sources added.</SettingsMessage>
        </Show>
      </SettingsGroup>
      <Show when={!settled(sources)?.error && settled(sources)}>
        <For each={settled(sources)?.profiles}>
          {(profile) => (
            <ReleaseSettings
              profile={profile}
              matches={profile.sha256 === activeHash()}
              busy={busy()}
              platform={props.platform}
              reveal={props.reveal}
              choose={(kind) => void run(() => props.symbols.chooseProfile!(profile.sha256, kind))}
              reset={(kind) => void run(() => props.symbols.resetProfile!(profile.sha256, kind))}
              openCatalog={props.openCatalog ? () => props.openCatalog!(profile.sha256) : undefined}
            />
          )}
        </For>
        <Show when={extraSources().length}>
          <SettingsGroup title="Additional symbol sources">
            <SettingsList class="symbols-files" aria-label="Symbol sources" aria-busy={busy()}>
              <For each={extraSources()}>
                {(source) => (
                  <li>
                    <SettingRow
                      as="div"
                      label={
                        <>
                          {kinds.find(({ kind }) => kind === source.kind)?.label}
                          <StatusChip tone={source.error ? 'bad' : 'ok'}>
                            {source.error ? 'Unreadable' : 'Found'}
                          </StatusChip>
                        </>
                      }
                      description={
                        <>
                          <FilePath
                            path={source.path}
                            platform={props.platform}
                            reveal={source.error ? undefined : props.reveal}
                          />
                          <Show when={source.error}>
                            <ErrorLine message={explainError(source.error!, source.path)} detail={source.error} />
                          </Show>
                          <ul class="symbols-images" aria-label="Firmware images">
                            <For each={source.images}>
                              {(entry) => (
                                <li>
                                  <span>
                                    {deviceNameOf(entry.device)} · OS {entry.firmware}
                                  </span>
                                  <Show when={!source.error && entry.sha256.toLowerCase() === activeHash()}>
                                    <StatusChip tone="ok">Matches target</StatusChip>
                                  </Show>
                                  <HashButton hash={entry.sha256} />
                                </li>
                              )}
                            </For>
                          </ul>
                        </>
                      }
                    >
                      <Button
                        disabled={busy()}
                        aria-label={`Remove ${source.path}`}
                        onClick={() => void run(() => props.symbols.remove(source.path))}
                      >
                        Remove
                      </Button>
                    </SettingRow>
                  </li>
                )}
              </For>
            </SettingsList>
          </SettingsGroup>
        </Show>
      </Show>
    </div>
  );
}

/** The first 12 characters of a firmware hash; the full hash is its title, and a click copies it. */
function HashButton(props: { hash: string }) {
  return (
    <button
      type="button"
      class="hash-chip"
      title={`${props.hash}\nSHA-256 of the firmware image. Click to copy.`}
      aria-label={`Copy firmware hash ${props.hash}`}
      onClick={() => void copyToClipboard(props.hash).catch(() => {})}
    >
      {props.hash.slice(0, 12)}
    </button>
  );
}

function ReleaseSettings(props: {
  profile: FirmwareProfile;
  matches: boolean;
  busy: boolean;
  platform: Platform;
  reveal?(path: string): Promise<void>;
  choose(kind: ProfileSymbolKind): void;
  reset(kind: ProfileSymbolKind): void;
  openCatalog?(): void;
}) {
  const name = () => deviceNameOf(props.profile.device);
  return (
    <SettingsGroup
      title={`${name()} · OS ${props.profile.firmware}`}
      badge={
        <Show when={props.matches}>
          <StatusChip tone="ok">Matches target</StatusChip>
        </Show>
      }
    >
      <SettingsList aria-label={`${name()} firmware files`}>
        <For each={profileKinds}>
          {({ kind, label }) => {
            const row = () => props.profile.sources[kind];
            const state = () => symbolFileState(kind, { path: row().path, custom: row().override, error: row().error });
            return (
              <li>
                <SettingRow
                  as="div"
                  label={
                    <>
                      {label}
                      <StatusChip tone={state().chip.tone}>{state().chip.label}</StatusChip>
                    </>
                  }
                  description={
                    <>
                      <FilePath
                        path={row().path}
                        platform={props.platform}
                        reveal={row().error ? undefined : props.reveal}
                      />
                      <Show when={state().message}>
                        {(message) => (
                          <ErrorLine
                            message={message()}
                            detail={state().detail}
                            tone={state().optionalMissing ? 'muted' : 'error'}
                          />
                        )}
                      </Show>
                    </>
                  }
                >
                  <Show when={kind === 'catalog' && props.profile.review && props.openCatalog}>
                    <Button onClick={props.openCatalog}>Open Catalog</Button>
                  </Show>
                  <Show when={row().override}>
                    <Button disabled={props.busy} onClick={() => props.reset(kind)}>
                      Use Default
                    </Button>
                  </Show>
                  <Button
                    disabled={props.busy}
                    aria-label={`Choose ${label} for ${name()}`}
                    onClick={() => props.choose(kind)}
                  >
                    Choose…
                  </Button>
                </SettingRow>
              </li>
            );
          }}
        </For>
      </SettingsList>
    </SettingsGroup>
  );
}
