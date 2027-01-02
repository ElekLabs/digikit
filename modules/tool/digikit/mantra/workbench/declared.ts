import type { QueryError, QueryOutcome } from '@digi/module-ui';
import type { Param } from './gen/mantra_pb.js';
import type { MantraService } from './mantra-service.ts';

/** A generator and its params, as the device declares them. */
export interface Declared {
  name: string;
  label: string;
  description: string;
  params: Param[];
  /** `Generator.script_hash` */
  scriptHash: number;
}

type Read = <T>(run: () => Promise<QueryOutcome<T>>) => Promise<QueryOutcome<T>>;

/**
 * Reads all generators and their params, one request each, through `read`.
 * Returns the first failure.
 */
export async function readDeclared(service: MantraService, read: Read): Promise<{ ok: true; value: Declared[] } | { ok: false; error: QueryError }> {
  const generators: Declared[] = [];
  let total = 1;
  for (let index = 0; index < total; index++) {
    const out = await read(() => service.getGenerator({ index }));
    if (!out.ok) return out;
    total = out.value.total;
    const g = out.value.found ? out.value.generator : undefined;
    if (!g) continue;
    const params: Param[] = [];
    for (let param = 0; param < g.paramCount; param++) {
      const answer = await read(() => service.getParam({ generator: index, param }));
      if (!answer.ok) return answer;
      if (answer.value.found && answer.value.param) params.push(answer.value.param);
    }
    generators.push({ name: g.name, label: g.label, description: g.description, params, scriptHash: g.scriptHash });
  }
  return { ok: true, value: generators };
}

/** The compiled script of the generator at `index`, read in pieces. None when it is gone or changed during the read. */
export async function readScript(
  service: MantraService,
  read: Read,
  index: number,
): Promise<{ ok: true; value: { scriptHash: number; bytes: Uint8Array } | undefined } | { ok: false; error: QueryError }> {
  const bytes: number[] = [];
  let scriptHash: number | undefined;
  for (;;) {
    const out = await read(() => service.getScript({ index, offset: bytes.length }));
    if (!out.ok) return out;
    const piece = out.value;
    if (!piece.found || piece.data.length === 0 || (scriptHash !== undefined && piece.scriptHash !== scriptHash)) return { ok: true, value: undefined };
    scriptHash = piece.scriptHash;
    bytes.push(...piece.data);
    if (bytes.length >= piece.size) return { ok: true, value: { scriptHash, bytes: Uint8Array.from(bytes) } };
  }
}

/** The compiled script of the generator `name` in the device's list of now. value is undefined when it has none. */
export async function readScriptNamed(
  service: MantraService,
  read: Read,
  name: string,
): Promise<{ ok: true; value: Uint8Array | undefined } | { ok: false; error: QueryError }> {
  for (let index = 0, total = 1; index < total; index++) {
    const out = await read(() => service.getGenerator({ index }));
    if (!out.ok) return out;
    total = out.value.total;
    if (!out.value.found || out.value.generator?.name !== name) continue;
    const script = await readScript(service, read, index);
    return script.ok ? { ok: true, value: script.value?.bytes } : script;
  }
  return { ok: true, value: undefined };
}
