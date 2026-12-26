import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

const here = import.meta.dirname;

/** Builds the sources for the host and runs them; a failed check of a driver aborts it. */
function run(sources: readonly string[]) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shortcut-manager-'));
  try {
    const binary = path.join(directory, 'logic');
    execFileSync('cc', [
      '-std=c11',
      '-Wall',
      '-Wextra',
      '-Werror',
      '-Wno-unknown-pragmas',
      '-I',
      path.join(here, '../../../../../sdk/include'),
      ...sources.map((source) => path.join(here, source)),
      '-o',
      binary,
    ]);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}

test('the rows of the page: modules, key texts and marks', () => {
  run(['rows-driver.c', '../src/c/key_text.c', '../src/c/shortcut_list.c']);
});

test('the page and its lists over a fake service', () => {
  run([
    'page-driver.c',
    'fake_service.c',
    'fake_focus.c',
    '../src/c/page_lists.c',
    '../src/c/shortcut_page.c',
    '../src/c/shortcut_list.c',
    '../src/c/key_text.c',
  ]);
});
