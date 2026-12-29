// The sampler service of a target as the command port answers it (services/sampler, its `Command` part), without a target: it holds a run,
// and `run` is what the guest did since. The bytes are written here from the service's wire description, not with the client's code.
import { SAMPLER_OP, SAMPLER_SERVICE, ServiceRefused, type ServiceCommand } from '@digi/dk-session/sampler';

const OFF = 0;
const RUNNING = 1;
const PAGE_HEADER = 32;
const PAGE_ROWS = 103;

export function createFakeSampler() {
  let rate = 0;
  let window = 0;
  let status = OFF;
  let live = { samples: [] as [number, number][], idle: 0 };
  let closed = live;
  const fake = {
    gone: false,
    /** The rate of the run; 0: none. */
    rate: () => (status === RUNNING ? rate : 0),
    /** What a run sees: addresses with their counts, and the samples in the idle loop. */
    run({ samples = [] as [number, number][], idle = 0 }) {
      if (status !== RUNNING) return;
      live.samples.push(...samples);
      live.idle += idle;
    },
    /** Another tool's run. */
    start(perSecond: number) {
      status = RUNNING;
      rate = perSecond;
    },
    /** The firmware was loaded again: a new service, with no run. */
    reload() {
      status = OFF;
      window = 0;
      live = closed = { samples: [], idle: 0 };
    },
    command: (async (service, op, body) => {
      if (fake.gone) throw new Error('the target is gone');
      if (service !== SAMPLER_SERVICE) throw new ServiceRefused(service, -73);
      const request = new DataView(body.buffer, body.byteOffset, body.byteLength);
      if (op === SAMPLER_OP.start) fake.start(request.getUint16(0));
      if (op === SAMPLER_OP.stop) status = OFF;
      if (op !== SAMPLER_OP.read) return reply(8);
      const after = request.getUint32(0);
      const first = request.getUint16(4);
      if (first === 0 && window <= after && status === RUNNING) {
        closed = live;
        live = { samples: [], idle: 0 };
        window++;
      }
      const running = status === RUNNING;
      const rows = running ? closed.samples : [];
      const page = rows.slice(first, first + PAGE_ROWS);
      const out = reply(PAGE_HEADER + page.length * 8);
      const view = new DataView(out.buffer);
      const idle = running ? closed.idle : 0;
      view.setUint32(
        8,
        rows.reduce((n, [, count]) => n + count, idle),
      );
      view.setUint32(12, idle);
      view.setUint16(28, rows.length);
      view.setUint16(30, first);
      page.forEach(([addr, count], i) => {
        view.setUint32(PAGE_HEADER + i * 8, addr);
        view.setUint32(PAGE_HEADER + i * 8 + 4, count);
      });
      return out;
    }) satisfies ServiceCommand,
  };
  function reply(length: number) {
    const out = new Uint8Array(length);
    const view = new DataView(out.buffer);
    out[0] = 1;
    out[1] = status;
    view.setUint16(2, status === RUNNING ? rate : 0);
    view.setUint32(4, window);
    return out;
  }
  return fake;
}
