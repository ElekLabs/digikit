import type { ModuleFileClient } from '@digi/module-ui';
import { realClock } from '../clock';
import type { MantraStore } from '../mantra-store';
import { loadInterpreter } from './interpreter';
import ScriptEditor from './ScriptEditor';
import { MESSAGES, ScriptLibrary } from './script-library';

export default function ScriptTab(props: { store: MantraStore; files: ModuleFileClient }) {
  // oxlint-disable-next-line solid/reactivity -- the store and the files belong to the page and do not change
  const { store, files } = props;
  const library = new ScriptLibrary({ files, device: store, clock: realClock });
  const off = () => {
    if (store.status() === 'loading') return { why: MESSAGES.device };
    if (store.status() === 'failed') {
      const why = store.unreachable() ? 'Connect a device or the emulator to save scripts.' : store.failure();
      return { why, retry: () => void store.open() };
    }
    return store.lost() ? { why: 'The device does not answer.' } : undefined;
  };
  return <ScriptEditor clock={realClock} interpreter={loadInterpreter} saving={{ library, off, revision: store.scriptsRevision }} />;
}
