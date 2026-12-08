import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { paneCommands, viewCommands } from '../src/view-commands';

// The native View menu keeps its own copy of the ids, labels and accelerators (macOS only, so Rust cannot import the table).
const rust = readFileSync(new URL('../../src-tauri/src/workspace_menu.rs', import.meta.url), 'utf8');
const list = (name: string) => {
  const body = new RegExp(`const ${name}: &\\[[^\\]]*\\] = &\\[([\\s\\S]*?)\\n\\];`).exec(rust)?.[1] ?? '';
  return [...body.matchAll(/\(([^)]*)\)/g)].map((m) => [...m[1].matchAll(/"([^"]*)"/g)].map((q) => q[1]));
};

test('the native View menu lists the pane and layout commands of the table', () => {
  expect(list('PANE_ACTIONS')).toEqual(Object.entries(paneCommands).map(([id, c]) => [id, c.label, c.accelerator]));
  expect(list('VIEW_ACTIONS')).toEqual(Object.entries(viewCommands).map(([id, c]) => [id, c.label]));
});
