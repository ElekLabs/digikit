import { compile, type Diagnostic, type ParamDecl } from '@digi/script-lang';
import { cell } from '../cell';
import type { Clock } from '../clock';

export const CHECK_AFTER_MS = 300;

export interface Script {
  bytes: Uint8Array;
  params: readonly ParamDecl[];
}

export interface Checked {
  diagnostics: Diagnostic[];
  /** from the last text that compiled */
  script: Script | undefined;
  /** true when `script` is older than the text */
  old: boolean;
}

/** Compiles the text a short time after typing stops. Keeps the last script that compiled. */
export class ScriptCheck {
  readonly #clock: Clock;
  readonly #result = cell<Checked>({ diagnostics: [], script: undefined, old: false });
  #cancel: (() => void) | undefined;

  constructor(clock: Clock) {
    this.#clock = clock;
  }

  result(): Checked {
    return this.#result.get();
  }

  edit(text: string): void {
    this.close();
    this.#cancel = this.#clock.after(CHECK_AFTER_MS, () => this.check(text));
  }

  check(text: string): void {
    const out = compile(text);
    const script = out.ok ? { bytes: out.bytes, params: out.params } : this.result().script;
    this.#result.set({ diagnostics: out.diagnostics, script, old: !out.ok && script !== undefined });
  }

  close(): void {
    this.#cancel?.();
    this.#cancel = undefined;
  }
}
