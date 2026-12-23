// The notices of the app: the one place a message for the user is raised, dismissed and written to the Log. A notice is a tone, a text and
// actions; every notice is also a line in the Log (an error says so with a Show Log action), written once: a failure a job, the session executor
// or an earlier notice wrote (`jobReported`) is not written again. The shell shows them (Notice.tsx).
import { createSignal } from 'solid-js';
import { jobReported, markReported } from '@digi/workbench-core/jobs/jobs.ts';
import type { LogLevel } from '@digi/workbench-core/log-level.ts';

export type NoticeTone = 'info' | 'warn' | 'error';

export interface NoticeAction {
  label: string;
  run(): void;
  disabled?(): boolean;
}

export interface Notice {
  readonly id: number;
  /** Notices with one key are one: a new one replaces the old. Without a key it is the tone and the text, so the same message is shown once. */
  readonly key: string;
  readonly tone: NoticeTone;
  readonly text: string;
  readonly actions: readonly NoticeAction[];
}

export interface NoticeInput {
  tone: NoticeTone;
  text: string;
  key?: string;
  actions?: readonly NoticeAction[];
}

const LEVEL: Record<NoticeTone, LogLevel> = { info: 'info', warn: 'warn', error: 'error' };

export function createNotices(deps: {
  /** The app's Log. */
  log(level: LogLevel, text: string, detail?: string): void;
  showLog(): void;
}) {
  const [notices, setNotices] = createSignal<readonly Notice[]>([]);
  let next = 1;

  /**
   * Show `input` and write its line. `cause` is the error it reports: when that is already in the Log it is not written again, and when it
   * is not, the line carries its message and the error is marked, so a later catch does not write it a second time.
   */
  function post(input: NoticeInput, cause?: unknown): void {
    const key = input.key ?? `${input.tone}:${input.text}`;
    const shown = notices().find((n) => n.key === key);
    if (shown?.text === input.text) return;
    const actions = [
      ...(input.actions ?? []),
      ...(input.tone === 'error' ? [{ label: 'Show Log', run: deps.showLog }] : []),
    ];
    const notice: Notice = { id: shown?.id ?? next++, key, tone: input.tone, text: input.text, actions };
    setNotices((all) => (shown ? all.map((n) => (n === shown ? notice : n)) : [...all, notice]));
    record(input.tone, input.text, cause);
  }

  /** Write the line of something shown elsewhere (the dialog's own error line) to the Log, with the same dedupe on `cause` as `post`. */
  function record(tone: NoticeTone, text: string, cause?: unknown): void {
    if (cause !== undefined && jobReported(cause)) return;
    deps.log(LEVEL[tone], text, cause instanceof Error && cause.message !== text ? cause.message : undefined);
    if (cause !== undefined) markReported(cause);
  }

  return {
    list: notices,
    /** A notice with this key is shown. */
    has: (key: string): boolean => notices().some((n) => n.key === key),
    post,
    record,
    /** The notice goes (its ×, or the thing it reported is over). */
    dismiss(id: number): void {
      setNotices((all) => all.filter((n) => n.id !== id));
    },
    clear(key: string): void {
      setNotices((all) => all.filter((n) => n.key !== key));
    },
  };
}

export type Notices = ReturnType<typeof createNotices>;
