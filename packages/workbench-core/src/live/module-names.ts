// Our code in the running emulator: the ship map of the image (`runtime.maps`), and the load table read from the guest's memory through the
// controller, so the guest runs nothing for it and needs no debug module. The table is read on every call; the names are built again when it
// differs.
import type { AddrMapJson, DkProf } from '@digi/dk-session/dkprof';
import { readLoadTable, type NameProf, type Peek, type RuntimeMaps } from '@digi/dk-session/log-names';
import type { EmuRpc } from '../host/host.ts';
import type { OurNames } from './code-names.ts';

/** `mem.cf.peek` as bytes: one big-endian longword a call. */
export function guestPeek(rpc: EmuRpc): Peek {
  return async (addr, len) => {
    const bytes = new DataView(new ArrayBuffer(Math.ceil(len / 4) * 4));
    for (let at = 0; at < len; at += 4) {
      const { value } = await rpc.call<{ value: number | string | null }>('mem.cf.peek', { addr: addr + at });
      if (value === null) throw new Error(`no memory at ${addr + at}`);
      bytes.setUint32(at, Number(value));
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
    let loads;
    try {
      loads = await readLoadTable(prof, running.ship, running.symbols, peek);
    } catch {
      // the table is not there to read (no system package on the card, the runtime is not up, or a module is being loaded)
    }
    const table = JSON.stringify(loads) ?? 'no load table';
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
