// Our code in the running emulator: the ship map of the image (`runtime.maps`), and the load table read from the guest's memory through the
// controller, so the guest runs nothing for it and needs no debug module. The table is read on every call; the names are built again when it
// differs.
import type { AddrMapJson, DkProf, LoadTableJson } from '@digi/dk-session/dkprof';
import { readLoadTable, type NameProf, type Peek, type RuntimeMaps } from '@digi/dk-session/log-names';
import type { EmuRpc } from '../host/host.ts';
import type { OurNames } from './code-names.ts';

/** The most longwords one `mem.cf.peek` reads. */
const PEEK_WORDS = 4096;

/**
 * `mem.cf.peek` as bytes, big-endian, a range in one call: a running emulator answers a call between two run chunks, so
 * a call a longword waits a chunk for each.
 */
export function guestPeek(rpc: EmuRpc): Peek {
  return async (addr, len) => {
    const words = Math.ceil(len / 4);
    const bytes = new DataView(new ArrayBuffer(words * 4));
    for (let done = 0; done < words; done += PEEK_WORDS) {
      const at = addr + 4 * done;
      const { values } = await rpc.call<{ values: (number | string | null)[] }>('mem.cf.peek', {
        addr: at,
        words: Math.min(PEEK_WORDS, words - done),
      });
      values.forEach((value, word) => {
        if (value === null) throw new Error(`no memory at ${at + 4 * word}`);
        bytes.setUint32(4 * (done + word), Number(value));
      });
    }
    return new Uint8Array(bytes.buffer, 0, len);
  };
}

export interface ModuleNameDeps {
  rpc: EmuRpc;
  prof(): Promise<NameProf & Pick<DkProf, 'addrLookup'>>;
  /** The address maps of the built modules of a device. */
  moduleMaps(device: string): Promise<string[]>;
}

/**
 * The reader of one measurement; it answers undefined where the image has no map of its own (stock). Where the load table
 * cannot be read, the image's own code is still named.
 */
export function createModuleNames(deps: ModuleNameDeps): () => Promise<OurNames | undefined> {
  const peek = guestPeek(deps.rpc);
  let image: Promise<{ ship: AddrMapJson; symbols: Record<string, number> } | undefined> | undefined;
  let built: OurNames | undefined;

  const readImage = async () => {
    try {
      const maps = await deps.rpc.call<RuntimeMaps>('runtime.maps');
      if (!maps.matches) return undefined;
      return { ship: JSON.parse(maps.ship) as AddrMapJson, symbols: maps.symbols };
    } catch {
      return undefined;
    }
  };

  return async () => {
    const running = await (image ??= readImage());
    if (!running) return undefined;
    const prof = await deps.prof();
    let loads: LoadTableJson | undefined;
    try {
      loads = await readLoadTable(prof, running.ship, running.symbols, peek);
    } catch {
      // the table is not there to read (no system package on the card, the runtime is not up, or a module is being loaded)
    }
    const table = loads ? JSON.stringify(loads) : 'no load table';
    if (built?.table === table) return built;
    const device = (running.ship.key as { device?: string }).device;
    const modules = loads && device ? await deps.moduleMaps(device) : [];
    const maps = [running.ship, ...modules.map((m) => JSON.parse(m) as AddrMapJson)];
    built = {
      table,
      resolve: (addresses, ret) => {
        const { results } = prof.addrLookup({
          maps,
          loads,
          ret,
          addrs: addresses.map((addr) => ({ cpu: 'cf', addr })),
        });
        return results.map((hit) =>
          hit.layer === 'our' && hit.name ? { name: hit.name, module: hit.module ?? undefined } : undefined,
        );
      },
    };
    return built;
  };
}
