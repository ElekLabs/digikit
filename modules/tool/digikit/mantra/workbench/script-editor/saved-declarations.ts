/** The generators that a device lists for the saved scripts of its card, for the preview with no device. */
import type { ModuleFileClient } from '@digi/module-ui';
import { compile } from '@digi/script-lang';
import { capitalFirst } from './capital-first';
import { MAX_SAVED } from './script-library';
import { scriptNameProblem } from './script-name';
import { SHIPPED } from './shipped-scripts';

/** A number of the script's bytes: other bytes, another number. */
const hashOf = (bytes: Uint8Array) => bytes.reduce((hash, byte) => (Math.imul(hash, 31) + byte) >>> 0, 1000);

export async function savedScripts(files: ModuleFileClient) {
  const names = (await files.list())
    .flatMap(({ name }) => (name.endsWith('.script') ? [name.slice(0, -'.script'.length)] : []))
    .filter((name) => !scriptNameProblem(name, Object.keys(SHIPPED)))
    .toSorted()
    .slice(0, MAX_SAVED);
  const found = [];
  for (const name of names) {
    const bytes = await files.read(`${name}.script`);
    // the declaration comes from the text: the preview has no reader of a compiled file
    const text = compile(new TextDecoder().decode(await files.read(`${name}.gen`).catch(() => new Uint8Array(0))));
    if (text.ok) found.push({ name, label: capitalFirst(name), description: text.description, params: text.params, bytes, scriptHash: hashOf(bytes) });
  }
  return found;
}
