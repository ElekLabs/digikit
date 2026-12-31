// oxlint-disable-next-line typescript/triple-slash-reference -- a program with another tsconfig needs this type too
/// <reference path="./inline.d.ts" />
import { compile } from '@digi/script-lang';
import gravity from '../../scripts/gravity.gen?raw';
import spiral from '../../scripts/spiral.gen?raw';
import wander from '../../scripts/wander.gen?raw';
import { capitalFirst } from './capital-first';

/** The text of the scripts that mantra ships, in the order of the device's list. */
export const SHIPPED = { gravity, spiral, wander } as const;

/** What the device's list says about each shipped script. */
export const shippedDeclarations = () =>
  Object.entries(SHIPPED).map(([name, text]) => {
    const script = compile(text);
    if (!script.ok) throw new Error(`${name}: ${script.diagnostics[0]!.message}`);
    return { name, label: capitalFirst(name), description: script.description, params: script.params, bytes: script.bytes };
  });
