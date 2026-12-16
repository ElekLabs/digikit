// The supported way to run named device targets for real after a foundation change that alters behaviour the tests rely on
// (docs/TESTING.md "Foundations"): `mise run test:fresh -- PROJECT:TARGET [PROJECT:TARGET ...]`.
// It sets DIGI_FRESH_PROOF to a new value for the run. That variable is an input of every device key (device-test-keys.mjs
// DEVICE_COMMON), so each named target gets a key no cache holds and runs; their builds replay as usual. Only the named targets run: the salt
// reaches no other target, and the next plain run keys as before.
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const targets = process.argv.slice(2);
const bad = targets.filter((t) => !/^[^:\s]+:test-device(--[\w-]+)?$/.test(t));
if (!targets.length || bad.length) {
  console.error(
    `usage: mise run test:fresh -- PROJECT:TARGET...   (a device run: core/runtime-boot-tests:test-device--boot-restart--dt2)${bad.length ? `\nnot a device run target: ${bad.join(', ')}` : ''}`,
  );
  process.exit(2);
}
const salt = `${Date.now()}-${process.pid}`;
for (const target of targets) {
  console.log(`fresh proof ${target} (DIGI_FRESH_PROOF=${salt})`);
  const done = spawnSync('node', ['tools/nx/nx.mjs', 'run', target], {
    cwd: root,
    stdio: 'inherit',
    env: { ...process.env, DIGI_FRESH_PROOF: salt },
  });
  if (done.status !== 0) process.exit(done.status ?? 1);
}
