import { C_SANITIZE_FLAGS } from '@digi/test-support/c-harness';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('pages draw the region over the viewport, cache failed peak fetches per token and show the zoom', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-pages-'));
  try {
    const binary = path.join(directory, 'pages-host');
    const module = path.join(import.meta.dirname, '..');
    const root = path.join(module, '../../../..');
    // The page's zoom and scroll are the runtime's dk_sample_viewport_* calls; the one Rust implementation (packages/dkcontrols) is built here under the import names.
    const rust = ['--edition', '2021', '-C', 'opt-level=1', '-C', 'panic=abort', '--out-dir', directory];
    execFileSync('rustc', [...rust, '--crate-type', 'rlib', '--crate-name', 'dkrt_sdk', path.join(root, 'runtime/core/sdk/src/lib.rs')]);
    execFileSync('rustc', [
      ...rust,
      '--crate-type',
      'rlib',
      '--crate-name',
      'dkcontrols',
      '--extern',
      `dkrt_sdk=${path.join(directory, 'libdkrt_sdk.rlib')}`,
      '-L',
      directory,
      path.join(root, 'packages/dkcontrols/src/lib.rs'),
    ]);
    execFileSync('rustc', [
      ...rust,
      '--crate-type',
      'staticlib',
      '--crate-name',
      'viewport_exports',
      '--extern',
      `dkcontrols=${path.join(directory, 'libdkcontrols.rlib')}`,
      '-L',
      directory,
      path.join(root, 'sdk/tests/host/viewport_exports.rs'),
    ]);
    execFileSync(
      'cc',
      [
        '-std=c11',
        '-Wall',
        '-Wextra',
        '-Werror',
        ...C_SANITIZE_FLAGS,
        '-I',
        path.join(module, '../../../../sdk/include'),
        '-I',
        path.join(module, 'src'),
        '-I',
        path.join(module, 'tests/stub'),
        path.join(module, 'tests/pages-host.c'),
        path.join(module, 'src/pages.c'),
        path.join(module, 'src/sample_view.c'),
        path.join(module, 'src/shot_play.c'),
        path.join(root, 'sdk/src/sample/loop_piece.c'),
        path.join(directory, 'libviewport_exports.a'),
        path.join(module, '../../../../runtime/apps/ui-components/src/sub_canvas.c'),
        // the waveform and its parts, and the PLAY mark, are the system package's (dk_waveform_*, dk_sample_view_play_glyph): the test compiles the same C
        ...['sample_view', 'frame_window', 'peaks', 'range_markers', 'playhead', 'waveform'].map((n) =>
          path.join(module, `../../../../runtime/apps/ui-components/src/${n}.c`),
        ),
        '-o',
        binary,
      ],
    );
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
