// The code of a release as the map asks about it: the maps of its processors, indexed.
import type { FirmwareCodeMap, FirmwareCpu, FirmwareParameterRef } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import { fullTitle, functionTitle } from '../function-name';

export interface AtlasFunction {
  /** `functionKey` of its identity. */
  key: string;
  cpu: FirmwareCpu;
  entry: number;
  /** In bytes. */
  size: number;
  title: string;
  fullTitle: string;
  named: boolean;
  /** The index of its block in its processor. */
  block: number;
}

export interface AtlasBlock {
  cpu: FirmwareCpu;
  index: number;
  name: string;
  functions: AtlasFunction[];
}

export interface AtlasProcessor {
  cpu: FirmwareCpu;
  count: number;
  blocks: AtlasBlock[];
}

export interface CodeAtlas {
  release: string;
  /** The DSP first. */
  processors: AtlasProcessor[];
  /** The parameters that a recorded run saw some function respond to. */
  measured: FirmwareParameterRef[];
  find(key: string): AtlasFunction | undefined;
  block(cpu: FirmwareCpu, index: number): AtlasBlock | undefined;
  callers(key: string): AtlasFunction[];
  callees(key: string): AtlasFunction[];
}

const ORDER: Record<FirmwareCpu, number> = { sharc: 0, coldfire: 1 };

export function codeAtlas(release: string, maps: readonly FirmwareCodeMap[]): CodeAtlas {
  const functions = new Map<string, AtlasFunction>();
  const callers = new Map<string, AtlasFunction[]>();
  const callees = new Map<string, AtlasFunction[]>();
  const add = (to: Map<string, AtlasFunction[]>, key: string, item: AtlasFunction) => {
    const list = to.get(key);
    if (list) list.push(item);
    else to.set(key, [item]);
  };
  const processors = maps
    .toSorted((a, b) => ORDER[a.cpu] - ORDER[b.cpu])
    .map((map): AtlasProcessor => {
      const items: AtlasFunction[] = map.functions.map((found) => ({
        key: functionKey({ release, cpu: map.cpu, entry: found.entry }),
        cpu: map.cpu,
        entry: found.entry,
        size: found.size,
        title: functionTitle(found),
        fullTitle: fullTitle(found),
        named: found.name !== null,
        block: -1,
      }));
      const blocks = map.blocks.map((made, index): AtlasBlock => {
        const members = made.functions.map((at) => items[at]!);
        for (const member of members) member.block = index;
        return { cpu: map.cpu, index, name: made.name, functions: members };
      });
      for (const item of items) functions.set(item.key, item);
      for (const [from, to] of map.calls) {
        add(callees, items[from]!.key, items[to]!);
        add(callers, items[to]!.key, items[from]!);
      }
      return { cpu: map.cpu, count: items.length, blocks };
    });
  const measured = new Map(maps.flatMap((map) => map.measured).map((parameter) => [parameter.id, parameter]));
  return {
    release,
    processors,
    measured: [...measured.values()],
    find: (key) => functions.get(key),
    block: (cpu, index) => processors.find((processor) => processor.cpu === cpu)?.blocks[index],
    callers: (key) => callers.get(key) ?? [],
    callees: (key) => callees.get(key) ?? [],
  };
}
