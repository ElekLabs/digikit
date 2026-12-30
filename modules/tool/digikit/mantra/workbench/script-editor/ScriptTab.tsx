import { scriptVm } from '@digi/script-lang';
import { realClock } from '../clock';
import ScriptEditor from './ScriptEditor';

const interpreter = async () => scriptVm((await import('@digi/script-lang/vm-wasm')).scriptVmWasm());

export default function ScriptTab() {
  return <ScriptEditor clock={realClock} interpreter={interpreter} />;
}
