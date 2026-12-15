// A refused install in the Log: one warning per refusal with its reason and its recovery as data, one error that refers to them, all of one job.
// The Transfer page's banner shows these entries and nothing else of the run (apps/desktop/ui/tests/transfer-page.test.tsx).
import { expect, test } from 'vitest';
import type { ServiceRefusal } from '../src/modules/services.ts';
import { recoveryOf, transferData } from '../src/transfer/entry-data.ts';
import { logTransferEvent } from '../src/transfer/event-log.ts';
import { createFakeTransferApp } from '../src/transfer/fake-app.ts';
import { runTransfer } from '../src/transfer/run-transfer.ts';
import { NothingInstalledError, serviceRefusalRecovery, serviceRefusalText } from '../src/transfer/transfer-core.ts';

const refusal: ServiceRefusal = { module: 'acme/refused', service: 'fx', kind: 'no-port', fw: '1.17' };

async function refusedInstall() {
  const app = createFakeTransferApp();
  app.target.startOn({ kind: 'emulator' });
  await runTransfer(app, 'Installing', async () => {
    logTransferEvent(app, { event: 'refuse', refusal });
    throw new NothingInstalledError(['acme/refused']);
  });
  return app;
}

test('a refusal is one warning with its reason as the text and its recovery as data', async () => {
  const app = await refusedInstall();
  const [warn] = app.state.banner.entries();
  const recovery = serviceRefusalRecovery([refusal], 'emulator');
  expect(recovery).toBeDefined();
  expect(warn).toMatchObject({
    source: 'transfer',
    level: 'warn',
    text: serviceRefusalText(refusal),
    detail: recovery!.hint,
    data: { kind: 'service-refusal', refusal, recovery },
  });
});

test('a failed install ends in one error that names the modules and refers to the warnings, of the same job', async () => {
  const app = await refusedInstall();
  const entries = app.state.banner.entries();
  expect(entries.map((e) => e.level)).toEqual(['warn', 'error']);
  expect(entries[1]!.text).toBe(
    'Installing: failed: nothing installed: acme/refused (the reasons are in the warnings above)',
  );
  expect(transferData(entries[1]!)).toEqual({ kind: 'install-failed', modules: ['acme/refused'] });
  expect(new Set(entries.map((e) => e.op)).size).toBe(1);
  expect(recoveryOf(entries)?.action).toBe('emulator');
  // the page keeps no second wording of the failure
  expect(app.state.error()).not.toContain('nothing installed');
});

test('the banner shows the entries of the last run only', async () => {
  const app = await refusedInstall();
  await runTransfer(app, 'Installing', async () => {});
  expect(app.state.banner.entries()).toEqual([]);
});

test('a failed write with no refusal shows its error entry in the banner, and the page words nothing itself', async () => {
  const app = createFakeTransferApp();
  app.target.startOn({ kind: 'emulator' });
  await runTransfer(app, 'Deleting', async () => {
    throw new Error('card is full');
  });
  const entries = app.state.banner.entries();
  expect(entries.map((e) => [e.level, e.text])).toEqual([['error', 'Deleting: failed: card is full']]);
  expect(app.state.error()).toBe('');
});

test("the log's Clear and its cap do not reach the banner", async () => {
  const app = await refusedInstall();
  for (let i = 0; i < 600; i++) app.env.log.write({ source: 'app', level: 'info', text: `line ${i}` });
  expect(app.state.banner.entries().map((e) => e.level)).toEqual(['warn', 'error']);
  app.env.log.clear();
  expect(app.state.banner.entries().map((e) => e.level)).toEqual(['warn', 'error']);
});
