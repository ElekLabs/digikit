import type { QueryError, QueryOutcome } from '@digi/module-ui';
import type { Param } from './gen/mantra_pb.js';
import type { MantraService } from './mantra-service';

/** A generator with its parameters, as the device declares it: the device sends the generator and then each parameter on its own. */
export interface Declared {
  name: string;
  label: string;
  description: string;
  params: Param[];
}

type Read = <T>(run: () => Promise<QueryOutcome<T>>) => Promise<QueryOutcome<T>>;

/** Reads every generator of the module and, for each, its parameters, one request each, through `read` (which queues and may refuse). The first failure is the result. */
export async function readDeclared(service: MantraService, read: Read): Promise<{ ok: true; value: Declared[] } | { ok: false; error: QueryError }> {
  const generators: Declared[] = [];
  let total = 1;
  for (let index = 0; index < total; index++) {
    const out = await read(() => service.getGenerator({ index }));
    if (!out.ok) return out;
    total = out.value.total;
    const g = out.value.found ? out.value.generator : undefined;
    if (!g) continue;
    const params: Param[] = [];
    for (let param = 0; param < g.paramCount; param++) {
      const answer = await read(() => service.getParam({ generator: index, param }));
      if (!answer.ok) return answer;
      if (answer.value.found && answer.value.param) params.push(answer.value.param);
    }
    generators.push({ name: g.name, label: g.label, description: g.description, params });
  }
  return { ok: true, value: generators };
}
