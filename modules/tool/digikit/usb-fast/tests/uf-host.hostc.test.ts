import { buildCHarness } from '@digi/test-support/c-harness';
import path from 'node:path';
import { test } from 'vitest';

// The real src/c/usb-fast.c on a fake SDK (uf-host.c): the stream parser, the nonce of the INFO reply, the speed-switch mask, the staging buffer and the session expiry.
test('usb-fast parser, nonce, staging buffer and session expiry, built from the module C file on a fake SDK', () => {
  buildCHarness({
    sources: [path.join(import.meta.dirname, 'uf-host.c')],
    includes: ['sdk/include'],
    // the module file asks for the target's `no-jump-tables` optimisation
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-unknown-pragmas'],
  }).run();
});
