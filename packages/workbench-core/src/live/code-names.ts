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

export interface CodeNames {
  /** The release of the running image, when it is known. */
  release?: string;
  /** One unit per address, in their order. `ret`: they are return addresses, the function of the call before each is meant. */
  identify(processor: LiveProcessor, addresses: number[], ret?: boolean): Promise<CodeUnit[]>;
}

export interface CodeNameSources {
  release?: string;
  /** The address map of the running image; absent where it has none. */
  ours?(addresses: number[], ret: boolean): Promise<(OurCode | undefined)[]>;
  /** The firmware index; absent where there is none. */
  functions?(
    release: string,
    addresses: number[],
    ret: boolean,
  ): Promise<((FirmwareFunctionRef & { offset: number }) | undefined)[]>;
}

export function createCodeNames(sources: CodeNameSources): CodeNames {
  const { release } = sources;
  return {
    release,
    async identify(processor, addresses, ret = false) {
      const units = new Map<number, CodeUnit>();
      // the second ColdFire runs its own program: neither resolver holds it
      if (processor === 'main') {
        let rest = [...new Set(addresses)];
        const ours = await sources.ours?.(rest, ret);
        if (ours) {
          rest = rest.filter((address, i) => {
            const code = ours[i];
            if (code) units.set(address, { kind: 'module', ...code });
            return !code;
          });
        }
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
