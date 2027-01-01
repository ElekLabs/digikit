import { scriptVm, type ScriptVm } from '@digi/script-lang/script-vm';

export type { ScriptVm };

/** A new interpreter. The wasm loads with the first call. */
export const loadInterpreter = async (): Promise<ScriptVm> => scriptVm((await import('@digi/script-lang/vm-wasm')).scriptVmWasm());
