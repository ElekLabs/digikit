// What the addresses of a running target are: our module code by the address map (dkaddrmap), everything else by the firmware index. Both
// resolvers are given; many addresses are asked in one call each.
import type { FirmwareCpu, FirmwareFunctionRef } from '../host/firmware-index.ts';
import type { LiveProcessor } from './live-source.ts';

/** A function has one identity: release, processor, entry. */
export interface FunctionId {
  release: string;
  cpu: FirmwareCpu;
  entry: number;
}

export const functionKey = ({ release, cpu, entry }: FunctionId): string => `${release} ${cpu} ${entry}`;

/** Code of ours at an address: a module's (with its id) or the runtime's. */
export interface OurCode {
  module?: string;
  name: string;
}

export type CodeUnit =
  | { kind: 'function'; id: FunctionId; ref: FirmwareFunctionRef }
  | ({ kind: 'module' } & OurCode)
  | { kind: 'unknown'; address: number };

/** Where our code sits now, and its names. `table` changes when a module is loaded or unloaded. */
export interface OurNames {
  table: string;
  resolve(addresses: number[], ret: boolean): (OurCode | undefined)[];
}

export interface CodeNames {
  /** The release of the running image, when it is known. */
  release?: string;
  /** Read again where our code sits, before addresses of a new window are named; true when it changed since the last call. */
  refresh(): Promise<boolean>;
  /** One unit per address, in their order. `ret`: they are return addresses, the function of the call before each is meant. */
  identify(processor: LiveProcessor, addresses: number[], ret?: boolean): Promise<CodeUnit[]>;
}

export interface CodeNameSources {
  release?: string;
  /** The address map of the running image; absent or undefined where it has none. */
  ours?(): Promise<OurNames | undefined>;
  /** The firmware index; absent where there is none. */
  functions?(
    release: string,
    addresses: number[],
    ret: boolean,
  ): Promise<((FirmwareFunctionRef & { offset: number }) | undefined)[]>;
}

const sameCode = (a?: OurCode, b?: OurCode) => a?.name === b?.name && a?.module === b?.module;

export function createCodeNames(sources: CodeNameSources): CodeNames {
  const { release } = sources;
  let current: OurNames | undefined;
  /** The names from before the last change, for the one window that saw both. */
  let before: OurNames | undefined;
  let read = false;
  return {
    release,
    async refresh() {
      const next = await sources.ours?.();
      const changed = read && next?.table !== current?.table;
      before = changed ? current : undefined;
      current = next;
      read = true;
      return changed;
    },
    async identify(processor, addresses, ret = false) {
      const units = new Map<number, CodeUnit>();
      // the second ColdFire runs its own program: neither resolver holds it
      if (processor === 'main') {
        let rest = [...new Set(addresses)];
        const now = current?.resolve(rest, ret);
        const then = before?.resolve(rest, ret);
        rest = rest.filter((address, i) => {
          const code = now?.[i];
          // an address that was other code before the change could be either in this window: it stays unnamed
          if (before && !sameCode(then?.[i], code)) return false;
          if (code) units.set(address, { kind: 'module', ...code });
          return !code;
        });
        if (release && rest.length) {
          const found = await sources.functions?.(release, rest, ret);
          found?.forEach((hit, i) => {
            if (!hit) return;
            const { offset: _, ...ref } = hit;
            units.set(rest[i]!, { kind: 'function', id: { release, cpu: ref.cpu, entry: ref.entry }, ref });
          });
        }
      }
      return addresses.map((address) => units.get(address) ?? { kind: 'unknown', address });
    },
  };
}
