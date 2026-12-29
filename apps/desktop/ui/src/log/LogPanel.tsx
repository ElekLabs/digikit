// The Log instrument: the header (Source, Show, Follow, the debug module state, Level, Save, Copy, Clear, Close) and the list. The dock around it (its panes and
// its handle) is Dock.tsx, and the preview puts it in a dock of its own. The rules are in log-core.ts, the runtime logs in log-follow.ts.
import { For, Show, createEffect, createMemo, createSignal, onCleanup, untrack } from 'solid-js';
import { sourceMenu } from './log-core';
import { copyText, formatTime, levelMark } from '@digi/workbench-core/log/log-text.ts';
import { filterEntries, isLogLevel, SHOW_LEVELS } from '@digi/workbench-core/log/log-filter.ts';
import { type Origin } from '@digi/workbench-core/log/log-entry.ts';
import { saveLog as saveLogEntries } from './log-save';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { cardLogView } from './log-cardlog-core';
import { levelOrigin, levelsOff } from './log-level-core';
import LogAddresses from './LogAddresses';
import LogLevelMenu from './LogLevelMenu';
import type { LogFollow } from './log-follow';
import type { OriginStatus } from './log-follow-core';
import type { LogReader } from './log';

export interface LogPanelProps {
  host: Host;
  follow: LogFollow;
  log: LogReader;
  /** Something is there to follow: the emulator runs, the MIDI port was chosen. */
  emulatorRunning(): boolean;
  devicePort(): string | undefined;
}

const NO_RUNTIME = 'The target has no digikit runtime.';
const followable = (running: boolean, status: OriginStatus) =>
  running && status !== 'no-runtime' && status !== 'absent';

export default function LogPanel(props: LogPanelProps) {
  const { entries, followOn, setFollowOn, clear, show, setShow } = untrack(() => props.log);
  const [logSource, setLogSource] = createSignal('all');
  const [expanded, setExpanded] = createSignal<ReadonlySet<number>>(new Set<number>());
  const [note, setNote] = createSignal('');
  let logList: HTMLOListElement | undefined;
  let stickToEnd = true;
  const timers: number[] = [];
  onCleanup(() => timers.forEach((t) => window.clearTimeout(t)));

  const visibleLog = createMemo(() => filterEntries(entries(), { source: logSource(), level: show() }));
  const hidden = () => entries().length - visibleLog().length;
  const showAll = () => {
    setShow('debug');
    setLogSource('all');
  };
  const live = (origin: Origin) =>
    origin === 'emulator'
      ? followable(props.emulatorRunning(), props.follow.status().emulator)
      : followable(!!props.devicePort(), props.follow.status().device);
  // The menu is rebuilt only when what it shows changes, not on every entry: the browser drops the choice of an open Source list
  // whose options are replaced under it. A memo per input passes on only a changed value.
  const same = (a: string[], b: string[]) => a.length === b.length && a.every((name, i) => name === b[i]);
  const moduleNames = (origin: Origin) => createMemo(() => props.follow.modules()[origin], undefined, { equals: same });
  const emulatorLogged = createMemo(() => entries().some((e) => e.source === 'emulator' && e.rt));
  const deviceLogged = createMemo(() => entries().some((e) => e.source === 'device'));
  const emulatorLive = createMemo(() => live('emulator'));
  const deviceLive = createMemo(() => live('device'));
  const emulatorModules = moduleNames('emulator');
  const deviceModules = moduleNames('device');
  const menu = createMemo(() =>
    sourceMenu({
      emulator: { live: emulatorLive(), logged: emulatorLogged(), modules: emulatorModules() },
      device: {
        port: props.devicePort(),
        live: deviceLive(),
        logged: deviceLogged(),
        modules: deviceModules(),
      },
    }),
  );
  // the menu's groups and options as keys: <For> keeps a node per key, so options that stay keep their elements
  const menuLabels = createMemo(() => menu().map((g) => g.label), undefined, { equals: same });
  const optionValues = (label: string) =>
    menu()
      .find((g) => g.label === label)
      ?.options.map((o) => o.value) ?? [];
  const optionOf = (label: string, value: string) =>
    menu()
      .find((g) => g.label === label)
      ?.options.find((o) => o.value === value);
  // a module that went away from the menu cannot stay selected
  createEffect(() => {
    const current = logSource();
    if (current !== 'all' && !menu().some((g) => g.options.some((o) => o.value === current && !o.disabled)))
      setLogSource('all');
  });
  const canFollow = () => live('emulator') || live('device');
  // the Level menu and the debug module indicator act on the origin chosen in Source
  const levelTarget = () => levelOrigin(logSource(), { emulator: live('emulator'), device: live('device') });
  const levelOff = () => {
    const origin = levelTarget();
    return levelsOff({
      origin,
      live: origin ? live(origin) : false,
      supported: origin ? props.follow.logcfg()[origin] : undefined,
    });
  };
  // the Card log button acts on the same origin as the Level menu; its state is read with the follower's rounds
  const card = () => {
    const origin = levelTarget();
    return cardLogView(origin ? props.follow.cardlog()[origin] : undefined, levelOff());
  };
  const toggleCard = async () => {
    const origin = levelTarget();
    if (!origin || card().disabled) return;
    try {
      await props.follow.setCardLog(origin, !card().pressed);
    } catch {
      flash('Card log failed', 3000);
    }
  };
  // the debug module (digikit/debug) is the log: loaded while the origin follows, not loaded when its runtime has no LOG capability
  const debugState = (): boolean | undefined => {
    const origin = levelTarget();
    const status = origin ? props.follow.status()[origin] : undefined;
    return status === 'following' || status === 'frozen' ? true : status === 'no-debug' ? false : undefined;
  };
  const debugTitle = () => {
    const origin = levelTarget();
    const on = debugState();
    if (!origin) return 'Choose Emulator or Device as Source to see the debug module state.';
    if (on === undefined) return `The ${origin} has not reported its debug module state.`;
    return on
      ? `The debug module is on. The ${origin} keeps the log.`
      : `The debug module is off. The ${origin} gives crash reports only.`;
  };
  // an origin that answers but has no debug module: the list says so
  const noDebugOrigin = () => {
    const status = props.follow.status();
    const origin = levelTarget();
    if (origin) return status[origin] === 'no-debug';
    return status.emulator === 'no-debug' || status.device === 'no-debug';
  };

  const toggleExpanded = (id: number) =>
    setExpanded((set) => {
      const next = new Set(set);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  const flash = (text: string, ms = 1500) => {
    setNote(text);
    timers.push(window.setTimeout(() => setNote(''), ms));
  };
  const copyLog = async () => {
    try {
      await navigator.clipboard.writeText(copyText(visibleLog()));
      flash('Copied');
    } catch {
      /* the clipboard may be blocked; the entries stay on screen */
    }
  };
  const saveLog = async () => {
    try {
      const where = await saveLogEntries(props.host.fs, visibleLog(), Date.now());
      if (where) flash('Saved', 2500);
    } catch {
      flash('Save failed', 3000);
    }
  };

  // newest at the bottom: follow it while the list is at the bottom
  createEffect(() => {
    visibleLog();
    queueMicrotask(() => {
      if (logList && stickToEnd) logList.scrollTop = logList.scrollHeight;
    });
  });

  return (
    <>
      <header>
        <strong>Log</strong>
        <span class="count" data-testid="log-count">
          {visibleLog().length === entries().length
            ? `${entries().length} entries`
            : `${visibleLog().length} of ${entries().length}`}
        </span>
        <span class="sp" />
        <select aria-label="Source" value={logSource()} onChange={(e) => setLogSource(e.currentTarget.value)}>
          <option value="all" selected={logSource() === 'all'}>
            All
          </option>
          {/* keyed by label and value, so a late module list adds options and leaves the existing ones (and the selection) alone */}
          <For each={menuLabels()}>
            {(label) => (
              <optgroup label={label}>
                <For each={optionValues(label)}>
                  {(value) => (
                    <option
                      value={value}
                      disabled={optionOf(label, value)?.disabled}
                      title={optionOf(label, value)?.title}
                      selected={value === logSource()}
                    >
                      {optionOf(label, value)?.label}
                    </option>
                  )}
                </For>
              </optgroup>
            )}
          </For>
        </select>
        <label
          class="show-filter"
          title="The least serious level of the app's entries to list. The card log has its own Record level menu."
        >
          Show:{' '}
          <select
            aria-label="Show"
            value={show()}
            onChange={(e) => isLogLevel(e.currentTarget.value) && setShow(e.currentTarget.value)}
          >
            <For each={SHOW_LEVELS}>
              {(o) => (
                <option value={o.level} selected={o.level === show()}>
                  {o.label}
                </option>
              )}
            </For>
          </select>
        </label>
        <button
          type="button"
          class="tb small"
          classList={{ on: followOn() && canFollow() }}
          aria-pressed={followOn() && canFollow()}
          disabled={!canFollow()}
          title={canFollow() ? 'Read the runtime log of the emulator and the device.' : NO_RUNTIME}
          onClick={() => setFollowOn(!followOn())}
        >
          Follow
          <Show when={followOn() && canFollow()}>
            <i class="follow-dot" aria-hidden="true" />
          </Show>
        </button>
        <span
          class="tb small chip"
          classList={{
            'dbg-on': debugState() === true,
            'dbg-off': debugState() === false,
            'dbg-unknown': debugState() === undefined,
          }}
          role="status"
          aria-label={`Debug module ${debugState() === undefined ? 'unknown' : debugState() ? 'on' : 'off'}`}
          title={debugTitle()}
        >
          {debugState() === false ? 'Debug module off' : debugState() ? 'Debug module on' : 'Debug module'}{' '}
          <i class="debug-dot" aria-hidden="true" />
        </span>
        <button
          type="button"
          class="tb small"
          classList={{ on: card().pressed, 'card-warn': card().warn }}
          aria-pressed={card().pressed}
          disabled={card().disabled}
          title={card().title}
          onClick={() => void toggleCard()}
        >
          {card().label}
          <Show when={card().dot}>
            <i class="follow-dot" aria-hidden="true" />
          </Show>
        </button>
        <LogLevelMenu follow={props.follow} origin={levelTarget} off={levelOff} />
        <button
          type="button"
          class="tb small"
          disabled={visibleLog().length === 0}
          title="Save the shown entries to a file."
          onClick={() => void saveLog()}
        >
          {note() === 'Saved' || note() === 'Save failed' ? note() : 'Save'}
        </button>
        <button
          type="button"
          class="tb small"
          disabled={visibleLog().length === 0}
          title="Copy the shown entries with their details."
          onClick={() => void copyLog()}
        >
          {note() === 'Copied' ? 'Copied' : 'Copy'}
        </button>
        <button
          type="button"
          class="tb small"
          disabled={entries().length === 0}
          onClick={() => {
            clear();
            setExpanded(new Set<number>());
          }}
        >
          Clear
        </button>
      </header>
      <Show when={hidden() > 0}>
        <p class="log-hidden">
          {hidden()} {hidden() === 1 ? 'entry' : 'entries'} hidden by the filter
          <button type="button" class="tb small" onClick={showAll}>
            Show all
          </button>
        </p>
      </Show>
      <ol
        class="log-list"
        data-place="Log"
        ref={logList}
        onScroll={(e) => {
          const el = e.currentTarget;
          stickToEnd = el.scrollHeight - el.scrollTop - el.clientHeight < 8;
        }}
      >
        <Show when={noDebugOrigin()}>
          <li class="empty notice">The debug module is off. Only crash reports show.</li>
        </Show>
        <For
          each={visibleLog()}
          fallback={
            <Show when={!noDebugOrigin() && !entries().length}>
              <li class="empty">Nothing logged yet.</li>
            </Show>
          }
        >
          {(entry) => (
            <li
              classList={{ bad: entry.level === 'error', warn: entry.level === 'warn', dim: entry.level === 'debug' }}
            >
              <div class="row">
                <time>{formatTime(entry.at)}</time>
                <span class="src">
                  {entry.source}
                  {levelMark(entry.level)}
                </span>
                <span class="text" title={entry.text}>
                  {entry.text}
                </span>
                <Show when={entry.detail}>
                  <button
                    type="button"
                    class="more"
                    aria-expanded={expanded().has(entry.id)}
                    aria-label={expanded().has(entry.id) ? 'Hide the full output' : 'Show the full output'}
                    title={expanded().has(entry.id) ? 'Hide the full output' : 'Show the full output'}
                    onClick={() => toggleExpanded(entry.id)}
                  >
                    {expanded().has(entry.id) ? '▾' : '▸'}
                  </button>
                </Show>
              </div>
              <Show when={entry.addresses}>
                {(addresses) => <LogAddresses addresses={addresses()} all={expanded().has(entry.id)} />}
              </Show>
              <Show when={entry.detail && expanded().has(entry.id)}>
                <pre class="detail">{entry.detail}</pre>
              </Show>
            </li>
          )}
        </For>
      </ol>
    </>
  );
}
