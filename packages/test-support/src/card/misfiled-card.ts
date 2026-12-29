// A card as an older install left it: every module file in modules/tool/ whatever its type, built by an older packer (the module id in the header is readable,
// the header table is not), beside empty kind folders and a port file. The module ids are placeholders; their authors are card-a, card-b and card-c.

export const MISFILED_MACHINES = [
  'card-a/machine-1',
  'card-a/machine-2',
  'card-b/machine-3',
  'card-b/machine-4',
  'card-b/machine-5',
] as const;
export const MISFILED_EFFECTS = ['card-a/fx-1', 'card-a/fx-2'] as const;
export const MISFILED_LFO_SHAPES = ['card-a/lfo-1'] as const;
export const MISFILED_TOOLS = [
  'card-a/tool-1',
  'card-a/tool-2',
  'card-a/tool-3',
  'card-a/tool-4',
  'card-a/tool-5',
  'card-c/tool-6',
] as const;

/** The module ids of the files in modules/tool/. */
export const MISFILED_IDS: readonly string[] = [
  ...MISFILED_MACHINES,
  ...MISFILED_EFFECTS,
  ...MISFILED_LFO_SHAPES,
  ...MISFILED_TOOLS,
];

/** The store path the card holds the module at. */
export const misfiledPath = (id: string): string => `modules/tool/${id.replace('/', '-')}.dkm`;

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
export const misfiledCard = (): { files: Map<string, Uint8Array>; dirs: string[] } => ({
  files: new Map([
    ...MISFILED_IDS.map((id) => [misfiledPath(id), oldModule(id)] as const),
    ['ports/dt2-1.17.dkport', new Uint8Array(16).fill(1)],
  ]),
  dirs: ['modules/fx', 'modules/lfo-shape', 'modules/machine'],
});
