// Decodes the files that `packages/patchkit/tests/artifact_format_v4.rs` packed with patchkit.wasm (`pk_decode_header`, the decoder of the workbench) and prints their header
// tables as JSON. Usage: node decode.ts DIR PATCHKIT_WASM (the files `service.dks` and `module.dkm`).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';

const [dir, wasm] = [process.argv[2], process.argv[3]];
const reader = await DkNeeds.create(new Uint8Array(readFileSync(wasm)));
const table = (name: string) => reader.header(new Uint8Array(readFileSync(join(dir, name))))?.table ?? null;
console.log(JSON.stringify({ service: table('service.dks'), module: table('module.dkm') }));
