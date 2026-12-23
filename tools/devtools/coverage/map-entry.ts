export interface MapEntry {
  cpu: string;
  addr: number;
  size: number;
  name: string;
  layer?: string;
  module?: string;
}

/** A code symbol of our own ColdFire code: not a section (`.text`), not a static (the statics of a service are upper case: `DKRT_FX_COUNTS`). */
export const isFunction = (e: MapEntry) =>
  e.cpu === 'cf' &&
  e.layer !== 'anchor' &&
  e.layer !== 'fw' &&
  e.size > 0 &&
  !e.name.startsWith('.') &&
  !/^[A-Z0-9_]+$/.test(e.name);
