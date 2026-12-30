// How far into the map the person is: the whole release, one processor, one block, one function. Going in and out
// are the only changes.
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import type { AtlasFunction, CodeAtlas } from './code-atlas';

export type MapFocus =
  | { level: 'map' }
  | { level: 'processor'; cpu: FirmwareCpu }
  | { level: 'block'; cpu: FirmwareCpu; block: number }
  | { level: 'function'; cpu: FirmwareCpu; block: number; entry: number };

export const WHOLE_MAP: MapFocus = { level: 'map' };

/** What can be clicked. */
export type MapTarget =
  | { kind: 'processor'; cpu: FirmwareCpu }
  | { kind: 'block'; cpu: FirmwareCpu; block: number }
  | { kind: 'function'; of: AtlasFunction };

export const focusOnFunction = (of: AtlasFunction): MapFocus => ({
  level: 'function',
  cpu: of.cpu,
  block: of.block,
  entry: of.entry,
});

/** A function opens from inside its block; from further out, a click on it goes into the block first. */
export function goInto(focus: MapFocus, target: MapTarget): MapFocus {
  if (target.kind === 'processor') return { level: 'processor', cpu: target.cpu };
  if (target.kind === 'block') return { level: 'block', cpu: target.cpu, block: target.block };
  const inside = focus.level === 'block' || focus.level === 'function';
  return inside ? focusOnFunction(target.of) : { level: 'block', cpu: target.of.cpu, block: target.of.block };
}

export function goOut(focus: MapFocus): MapFocus {
  switch (focus.level) {
    case 'function':
      return { level: 'block', cpu: focus.cpu, block: focus.block };
    case 'block':
      return { level: 'processor', cpu: focus.cpu };
    case 'processor':
    case 'map':
      return WHOLE_MAP;
  }
}

/** The part of the map that fills the picture: a function is shown within its block. */
export const scopeOf = (focus: MapFocus): MapFocus => (focus.level === 'function' ? goOut(focus) : focus);

/** The focus as far as the atlas has it: a rebuilt database may have lost a block or a function. */
export function withinAtlas(focus: MapFocus, atlas: CodeAtlas): MapFocus {
  if (focus.level === 'map') return focus;
  if (!atlas.processors.some((processor) => processor.cpu === focus.cpu)) return WHOLE_MAP;
  if (focus.level === 'processor') return focus;
  if (focus.level === 'block') return atlas.block(focus.cpu, focus.block) ? focus : goOut(focus);
  const found = atlas.find(functionKey({ release: atlas.release, cpu: focus.cpu, entry: focus.entry }));
  return found ? focusOnFunction(found) : withinAtlas(goOut(focus), atlas);
}

export interface Crumb {
  label: string;
  focus: MapFocus;
}

/** The way from the whole map to the focus. */
export function crumbs(focus: MapFocus, atlas: CodeAtlas, names: Record<FirmwareCpu, string>): Crumb[] {
  const way: Crumb[] = [{ label: 'All code', focus: WHOLE_MAP }];
  if (focus.level === 'map') return way;
  way.push({ label: names[focus.cpu], focus: { level: 'processor', cpu: focus.cpu } });
  if (focus.level === 'processor') return way;
  const block = atlas.block(focus.cpu, focus.block);
  way.push({ label: block?.name ?? 'block', focus: { level: 'block', cpu: focus.cpu, block: focus.block } });
  if (focus.level === 'block') return way;
  const found = atlas.find(functionKey({ release: atlas.release, cpu: focus.cpu, entry: focus.entry }));
  way.push({ label: found?.title ?? focus.entry.toString(16), focus });
  return way;
}
