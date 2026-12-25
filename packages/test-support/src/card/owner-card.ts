// A card as an older install left it: every module file in modules/tool/ whatever its type, built by an older packer (the module id in the header is readable,
// the header table is not), beside empty kind folders and a port file.

/** The module ids of the files in modules/tool/. */
export const OWNER_CARD_IDS = [
  ...[
    'ascend',
    'debug',
    'freqshift',
    'lfo_shapes_1',
    'pluck',
    'probe',
    'project-manager',
    'remote',
    'shot',
    'usb-fast',
  ].map((name) => `digikit/${name}`),
  'fadedlimes/analog',
  'fadedlimes/bd',
  'fadedlimes/pd',
  'tools/bootscreen',
];

/** The store path the card holds the module at. */
export const ownerCardPath = (id: string): string => `modules/tool/${id.replace('/', '-')}.dkm`;

/** A file of the module format whose header table has version 3: the header (magic, size, name) reads, the table does not. */
function oldModule(id: string): Uint8Array {
  const b = new Uint8Array(0xa8);
  const v = new DataView(b.buffer);
  b.set(new TextEncoder().encode('DKMF'));
  v.setUint32(8, b.length);
  b.set(new TextEncoder().encode(id), 0x40);
  v.setUint32(0x90, 0xa0);
  v.setUint32(0x94, 8);
  v.setUint32(0xa0, 0x444b5442);
  v.setUint16(0xa4, 3);
  return b;
}

/** The files and the empty folders of the card (new objects on each call). */
export const ownerCard = (): { files: Map<string, Uint8Array>; dirs: string[] } => ({
  files: new Map([
    ...OWNER_CARD_IDS.map((id) => [ownerCardPath(id), oldModule(id)] as const),
    ['ports/dt2-1.17.dkport', new Uint8Array(16).fill(1)],
  ]),
  dirs: ['modules/fx', 'modules/lfo-shape', 'modules/machine'],
});
