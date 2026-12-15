import type { DkInfoFull } from './dkupload-core.ts';
import type { SamplesKind } from './samples.ts';

const CARD_TOO_SMALL = 5; // INFO card_state

export interface SampleLocation {
  kind: SamplesKind;
  label: string;
  apply: 'live' | 'restart';
  description?: string;
  readOnly?: boolean;
  unavailable?: string;
}

/** Resolve the profile's locations against the runtime on this connection. */
export function sampleLocations(
  kinds: readonly SamplesKind[],
  info: Pick<DkInfoFull, 'card_read_only' | 'card_state'> | null,
  slotApply: SampleLocation['apply'] = 'live',
): SampleLocation[] {
  const hasSlots = kinds.includes('stock-slots');
  return kinds.flatMap((kind): SampleLocation[] => {
    switch (kind) {
      case 'stock-slots':
        return [{ kind, label: 'Sample Slots', apply: slotApply }];
      case 'stock-rpc':
        return [{ kind, label: '+Drive Samples', apply: 'live' }];
      case 'digikit': {
        if (!info && kinds.length > 1) return [];
        const unavailable = !info
          ? 'The digikit runtime is required to access this sample pool.'
          : info.card_state === CARD_TOO_SMALL
            ? 'The card is too small for the digikit store.'
            : undefined;
        return [
          {
            kind,
            label: 'digikit Sample Pool',
            apply: 'live',
            ...(hasSlots ? { description: 'Files are stored here. The stock engine plays from Sample Slots.' } : {}),
            readOnly: info?.card_read_only,
            unavailable,
          },
        ];
      }
    }
  });
}

export interface SamplePathIntent {
  /** The command writes (put, rm): a read-only location refuses it. */
  write?: boolean;
  /** The command names a numbered slot: only a slot location takes one. */
  slot?: boolean;
}

/**
 * Split a path as the workbench Samples pane shows it into its location and the folder inside that location. A device with one location takes the
 * path as it is. With two or more, the first segment names a location by its kind (`stock-slots`, `digikit`); the empty path is the list of
 * locations (`location` undefined; a write or a slot there is refused). An unknown, unavailable or (for a write) read-only location throws.
 */
export function resolveSamplePath(
  locations: readonly SampleLocation[],
  path: string,
  intent: SamplePathIntent = {},
): { location: SampleLocation | undefined; folder: string } {
  const only = locations.length === 1 ? locations[0] : undefined;
  const clean = path.replace(/^\/+|\/+$/g, '');
  const names = locations.map((l) => l.kind).join(', ');
  let location = only;
  let folder = clean;
  if (!only) {
    if (clean === '') {
      if (intent.write || intent.slot) throw new Error(`name a sample location first (one of: ${names})`);
      return { location: undefined, folder: '' };
    }
    const cut = clean.indexOf('/');
    const head = cut < 0 ? clean : clean.slice(0, cut);
    location = locations.find((l) => l.kind === head);
    if (!location) throw new Error(`unknown sample location "${head}" (one of: ${names})`);
    folder = cut < 0 ? '' : clean.slice(cut + 1);
  }
  if (!location) throw new Error('this device has no sample location');
  if (location.unavailable) throw new Error(`${location.kind}: ${location.unavailable}`);
  if (intent.write && location.readOnly) throw new Error(`${location.kind} is read-only`);
  if (intent.slot && location.kind !== 'stock-slots')
    throw new Error('--slot works only in a location with numbered sample slots (stock-slots)');
  return { location, folder };
}
