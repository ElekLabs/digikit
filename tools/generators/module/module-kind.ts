// The kinds of module that have a template (sdk/templates/KIND).
export const MODULE_KINDS = ['fx', 'lfo-shape', 'machine', 'service', 'tool'] as const;
export type ModuleKind = (typeof MODULE_KINDS)[number];
