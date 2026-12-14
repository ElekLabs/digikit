// The PGO state of the running binary: the one reading of `emu_build_info`, for the status bar warning and the Settings row.
export interface BuildInfo {
  pgo?: string | null;
  pgo_detail?: string | null;
  /** The profile the binary was compiled with; empty without one. */
  pgo_profile?: string | null;
  version?: string;
  repository?: string;
}

export const PGO_COMMAND = 'mise run perf:pgo:both';

export interface PgoState {
  /** `ok` is a profile that matches the build; `unknown` is a build that does not report its state. */
  kind: 'ok' | 'unknown' | 'missing' | 'mismatch';
  /** One line for the Settings row. */
  summary: string;
  /** The reason the launcher gave, as a sentence; empty when it gave none or the profile is valid. */
  reason: string;
  /** Whether the profile is a problem: the status bar warns and Settings shows the fix. */
  invalid: boolean;
  /** The fix, as a sentence; empty when valid. */
  fix: string;
  command: string;
  /** The profile used, when the build reports it. */
  profile?: string;
}

const INVALID = new Set(['stale', 'missing', 'failed', 'skipped', 'mismatch']);

const sentence = (text: string) => (!text || /[.!?]$/.test(text) ? text : `${text}.`);

export function pgoState(info: BuildInfo | undefined): PgoState {
  const state = info?.pgo;
  const profile = info?.pgo_profile?.trim() || undefined;
  const common = { command: PGO_COMMAND, profile };
  if (state === 'ok') {
    return {
      ...common,
      kind: 'ok',
      summary: 'Built with a profile that matches this build.',
      reason: '',
      invalid: false,
      fix: '',
    };
  }
  if (!state || !INVALID.has(state)) {
    return { ...common, kind: 'unknown', summary: 'Not reported by this build.', reason: '', invalid: false, fix: '' };
  }
  const mismatch = state === 'mismatch';
  return {
    ...common,
    kind: mismatch ? 'mismatch' : 'missing',
    summary: mismatch
      ? 'The profile does not match this build: DSP runs about 30% slower.'
      : 'Built without a profile: DSP runs about 30% slower.',
    reason: sentence(info?.pgo_detail?.trim() ?? ''),
    invalid: true,
    fix: `Run \`${PGO_COMMAND}\`, then relaunch.`,
  };
}

/** The status bar warning for a profile that is not valid; nothing when it is valid or unknown. */
export function pgoWarning(info: BuildInfo | undefined): { label: string; title: string } | undefined {
  const state = pgoState(info);
  if (!state.invalid) return undefined;
  return { label: 'no PGO', title: [state.summary, state.reason, state.fix].filter(Boolean).join('\n') };
}
