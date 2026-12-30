// Everything the map's view draws, as one value.
import type { FirmwareCpu, FirmwareMatches } from '@digi/workbench-core/host/firmware-index.ts';
import type { AtlasFunction, CodeAtlas } from './code-atlas';
import { unmeasured, type Highlight } from './highlight';
import type { Picture, Rect } from './layout-tiles';

export interface MapFilters {
  /** One processor only, if asked. */
  cpu?: FirmwareCpu;
  namedOnly: boolean;
  /** What the text found; none while nothing is typed or the answer is not there. */
  matches?: FirmwareMatches;
}

/** The functions that the search and the chips leave out: shown dim. */
export function dimmedBy(filters: MapFilters): (of: AtlasFunction) => boolean {
  const found = filters.matches && {
    sharc: new Set(filters.matches.sharc),
    coldfire: new Set(filters.matches.coldfire),
  };
  return (of) =>
    (!!filters.cpu && of.cpu !== filters.cpu) ||
    (filters.namedOnly && !of.named) ||
    (!!found && !found[of.cpu].has(of.entry));
}

export interface Link {
  kind: 'caller' | 'callee';
  from: Rect;
  to: Rect;
}

/** The calls to and from the selected function, between the tiles that are in the picture. */
export function linksOf(atlas: CodeAtlas, picture: Picture, selected: string): Link[] {
  const tiles = new Map(picture.tiles.map((tile) => [tile.key, tile]));
  const own = tiles.get(selected);
  if (!own) return [];
  const to = (kind: Link['kind'], others: AtlasFunction[]) =>
    others.flatMap((other): Link[] => {
      const tile = tiles.get(other.key);
      return tile ? [kind === 'caller' ? { kind, from: tile, to: own } : { kind, from: own, to: tile }] : [];
    });
  return [...to('caller', atlas.callers(selected)), ...to('callee', atlas.callees(selected))];
}

/** The places of the picture that hold processors the highlight says nothing of. */
export function unmeasuredPlaces(picture: Picture, highlight: Highlight | undefined): Rect[] {
  const processors = picture.frames.filter((frame) => frame.target.kind === 'processor');
  // inside a block the picture is that block alone
  const places = processors.length ? processors : picture.frames;
  return places.filter((frame) => unmeasured(highlight, frame.target.cpu));
}

export interface MapScene {
  picture: Picture;
  dim: (of: AtlasFunction) => boolean;
  highlight?: Highlight;
  /** Counts up to show the highlight's order again. */
  replay: number;
  selected?: Rect;
  links: Link[];
  /** The keyboard's place, while the map has the focus. */
  cursor?: Rect;
  /** False with reduced motion: nothing glides and nothing pulses. */
  motion: boolean;
}
