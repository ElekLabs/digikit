import { realClock } from '../clock';
import { loadInterpreter } from './interpreter';
import ScriptEditor from './ScriptEditor';

export default function ScriptTab() {
  return <ScriptEditor clock={realClock} interpreter={loadInterpreter} />;
}
