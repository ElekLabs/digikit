import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { record } from '../artifacts.ts';
import { panelKeys } from './panel-keys.ts';

/** Row of the first dynamic machine in the machine list: after the stock rows (DT2 7, DN2 5, finding 33). */
const DYNAMIC_ROW = { dt2: 7, dn2: 5 } as const;

/** By the panel: FUNC+SRC, the sole dynamic machine, on the selected track (TRIG 1). */
export async function selectDynamicMachine(
  runtime: Pick<TestRuntime, 'session' | 'ui'>,
  artifacts: string,
): Promise<string> {
  const { session } = runtime;
  const ui = panelKeys(runtime);
  await ui.tap('NO');
  await session.client.inputButton(session.key('FUNC'), true);
  try {
    await ui.settle(5);
    await ui.tap('SRC');
  } finally {
    await session.client.inputButton(session.key('FUNC'), false);
  }
  await ui.settle(205);
  for (let i = 0; i < 16; i++) await ui.tap('UP');
  for (let i = 0; i < DYNAMIC_ROW[session.options.device as 'dt2' | 'dn2']; i++) await ui.tap('DOWN');
  await ui.tap('YES', 300);
  await ui.tap('YES', 300);
  const page = await session.client.framebufferGet({ hash: true, data: true });
  record(artifacts, 'machine-page', page);
  return page.sha256 ?? '';
}
