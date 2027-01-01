// oxlint-disable-next-line typescript/triple-slash-reference -- a program with another tsconfig needs this type too
/// <reference path="./inline.d.ts" />
import { compile } from '@digi/script-lang';
import { capitalFirst } from './capital-first';

const files = import.meta.glob<string>('../../scripts/*.gen', { query: '?raw', import: 'default', eager: true });

/** The text of the scripts that mantra ships, by name, in the order of the device's list. */
export const SHIPPED: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(files).map(([path, text]) => [path.slice(path.lastIndexOf('/') + 1, -'.gen'.length), text]),
);

/** What the device's list says about each shipped script. */
export const shippedDeclarations = () =>
  Object.entries(SHIPPED).map(([name, text]) => {
    const script = compile(text);
    if (!script.ok) throw new Error(`${name}: ${script.diagnostics[0]!.message}`);
    return { name, label: capitalFirst(name), description: script.description, params: script.params, bytes: script.bytes };
  });
