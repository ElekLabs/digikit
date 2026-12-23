// The card commands seen through the session on a fake host and a fake load (the emulator target's own rules are in session-emulator-target.test.ts):
// a start that fails, and Replace, Export and Reveal.
import { emulatorOf, WorkspaceMountError } from '@digi/workbench-core/host/workspace.ts';
import { describe, expect, test } from 'vitest';
import { CARD, bench, checkpointed, recoveryWrites, setup } from '../fixtures/session-harness';

test('a start that fails offers Locate Firmware only when the firmware file is missing', async () => {
  const { workspace, host, firmware } = setup();
  await workspace.open();
  host.mount.mockRejectedValueOnce(new WorkspaceMountError('firmware-missing', 'the file is gone'));
  await workspace.start();
  expect(workspace.error()?.actions.map((a) => a.label)).toEqual(['Locate Firmware…', 'Show Log']);
  firmware.load.mockResolvedValueOnce({ kind: 'refused', reason: undefined });
  await workspace.start();
  expect(workspace.error()?.text).toBe('Start failed. See the Log.');
  await workspace.start();
  expect(workspace.error()).toBeUndefined();
});

test("a firmware picker that fails is the draft dialog's error line, not a notice, and picks nothing", async () => {
  const { session, notices } = setup({ pickFirmware: () => Promise.reject(new Error('no dialog')) });
  expect(await session.chooseFirmware()).toBeNull();
  expect(session.draftError()).toBe('Choosing firmware failed. no dialog');
  expect(notices.list()).toEqual([]);
});

test('the workspace wires the card owner: Replace asks, drops the checkpoint and restarts the running card on the new one', async () => {
  const { workspace, host, confirm, firmware, doc } = await checkpointed();
  await workspace.replaceCard('image');
  expect(confirm).toHaveBeenCalledOnce();
  expect(host.replaceCard).toHaveBeenCalledWith(doc.root, '/firmware.syx', true, true, 'image', '/cards/mine');
  expect(workspace.saved()?.document.emulator?.card).toEqual({
    origin: 'imported',
    baseSha256: 'b'.repeat(64),
    checkpoint: null,
  });
  expect(workspace.saved()?.document.emulator?.resume).toBeUndefined();
  expect(firmware.closeWorkspace).toHaveBeenCalledOnce();
  expect(firmware.load).toHaveBeenCalledTimes(2);
});

describe('the card commands', () => {
  const BASE = 'b'.repeat(64);
  /** A running workspace whose host replaces a card by an imported one. */
  async function running(options: Parameters<typeof setup>[0] = {}, start = true) {
    const made = setup(options);
    made.host.replaceCard.mockResolvedValue({
      ...emulatorOf(made.saved.document),
      card: { origin: 'imported', baseSha256: BASE, checkpoint: null },
    });
    await made.workspace.open();
    if (start) await made.workspace.start();
    made.host.pick.mockClear(); // the open's own picker
    made.confirm.mockClear();
    return made;
  }

  test('Replace asks first, then picks, builds the new base through the host, and restarts a running card', async () => {
    const { workspace, host, confirm, firmware } = await running();
    await workspace.replaceCard('image');
    expect(confirm).toHaveBeenCalledOnce();
    expect(confirm.mock.invocationCallOrder[0]).toBeLessThan(host.pick.mock.invocationCallOrder[0]!);
    expect(host.pick).toHaveBeenCalledExactlyOnceWith('image');
    expect(host.replaceCard).toHaveBeenCalledExactlyOnceWith(
      '/workspaces/demo',
      '/firmware.syx',
      true,
      true,
      'image',
      '/chosen',
    );
    expect(workspace.saved()?.document.emulator?.card).toEqual({
      origin: 'imported',
      baseSha256: BASE,
      checkpoint: null,
    });
    expect(workspace.edited()).toBe(true);
    expect(firmware.load).toHaveBeenCalledTimes(2);
    expect(workspace.card()).toBe(CARD);
  });

  test('a stopped card is replaced in the document and not started', async () => {
    const { workspace, firmware } = await running({}, false);
    await workspace.replaceCard('image');
    expect(workspace.saved()?.document.emulator?.card.baseSha256).toBe(BASE);
    expect(firmware.load).not.toHaveBeenCalled();
  });

  test('a cancelled question, a cancelled picker and a failed build leave the document and the card as they were', async () => {
    const declined = await running({ confirm: false });
    const unpicked = await running();
    unpicked.host.pick.mockResolvedValue(null);
    const failing = await running();
    failing.host.replaceCard.mockRejectedValue(new Error('card image must be a nonempty, 512-byte-aligned file'));
    const before = declined.saved.document;
    for (const made of [declined, unpicked, failing]) await made.workspace.replaceCard('image');
    expect(declined.host.pick).not.toHaveBeenCalled();
    expect(unpicked.host.replaceCard).not.toHaveBeenCalled();
    for (const made of [declined, unpicked, failing]) {
      expect(made.workspace.saved()?.document).toEqual(before);
      expect(made.workspace.edited()).toBe(false);
      expect(made.firmware.load).toHaveBeenCalledOnce();
      expect(made.workspace.card()).toBe(CARD);
    }
  });

  test('the card commands do nothing for a workspace with no emulator', async () => {
    const { workspace, host, confirm } = setup();
    host.open.mockResolvedValue(bench());
    await workspace.open();
    host.pick.mockClear();
    confirm.mockClear();
    await workspace.replaceCard('image');
    await workspace.exportCard();
    await workspace.revealCard();
    expect(confirm).not.toHaveBeenCalled();
    expect(host.pick).not.toHaveBeenCalled();
    expect(host.exportCard).not.toHaveBeenCalled();
    expect(host.revealCard).not.toHaveBeenCalled();
  });

  test('Export reads a running card first and writes the picked file; a stopped card is exported as the document names it', async () => {
    const live = await running();
    live.host.pick.mockResolvedValue('/out/Demo.img');
    live.host.persist.mockClear();
    await live.workspace.exportCard();
    expect(live.host.pick).toHaveBeenCalledExactlyOnceWith('export', 'Demo.img');
    expect(recoveryWrites(live.host)).toEqual([
      expect.objectContaining({ target: 'working', capture: 'overlay', card: CARD }),
    ]);
    expect(live.host.exportCard).toHaveBeenCalledExactlyOnceWith(
      '/workspaces/demo',
      live.saved.document,
      '/out/Demo.img',
    );
    expect(live.workspace.card()).toBe(CARD);

    const stopped = await running({}, false);
    await stopped.workspace.exportCard();
    expect(stopped.host.persist).not.toHaveBeenCalled();
    expect(stopped.host.exportCard).toHaveBeenCalledOnce();
  });

  test('Export writes the card as it was just read: the checkpoint the host named goes with the document it exports', async () => {
    const { workspace, host } = await running();
    host.persist.mockResolvedValue({
      root: '/workspaces/demo',
      machine: { checkpoint: 'e'.repeat(64), imageSha256: null },
    });
    await workspace.exportCard();
    expect(host.exportCard.mock.calls[0]![1].emulator?.card.checkpoint).toBe('e'.repeat(64));
  });

  test('Export waits for an autosave in flight, so the recovery overlay it wrote is not swept', async () => {
    const { workspace, host } = await running();
    await workspace.submit({ kind: 'rename', name: 'Edited' });
    const order: string[] = [];
    let finish!: () => void;
    let started!: () => void;
    const writing = new Promise<void>((resolve) => (started = resolve));
    host.persist.mockReset();
    host.persist.mockImplementationOnce(({ root }) => {
      order.push('autosave write');
      started();
      return new Promise((resolve) => (finish = () => resolve({ root })));
    });
    host.persist.mockImplementation(async ({ root }) => {
      order.push('recovery written');
      return { root };
    });
    host.exportCard.mockImplementation(async () => void order.push('exported'));
    const autosave = workspace.submit({ kind: 'autosave', why: 'edit' });
    await writing;
    const exporting = workspace.exportCard();
    await Promise.resolve();
    expect(order, 'the export waits for the autosave').toEqual(['autosave write']);
    finish();
    await Promise.all([autosave, exporting]);
    expect(order).toEqual(['autosave write', 'recovery written', 'exported']);
  });

  test('Export of an unchanged card writes no document and survives a cancel or a failure', async () => {
    const { workspace, host } = await running({}, false);
    await workspace.exportCard();
    expect(workspace.edited()).toBe(false);
    host.pick.mockResolvedValue(null);
    await workspace.exportCard();
    expect(host.exportCard).toHaveBeenCalledTimes(1);
    host.pick.mockResolvedValue('/out/x.img');
    host.exportCard.mockRejectedValueOnce(new Error('disk full'));
    await workspace.exportCard();
    expect(workspace.error()).toBeUndefined();
    await workspace.exportCard();
    expect(host.exportCard).toHaveBeenCalledTimes(3);
  });

  test('Reveal shows the card of the document', async () => {
    const { workspace, host, saved } = await running();
    await workspace.revealCard();
    expect(host.revealCard).toHaveBeenCalledExactlyOnceWith('/workspaces/demo', saved.document);
  });
});
