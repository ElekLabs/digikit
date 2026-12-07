import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { ofKind } from '@digi/regression/runtime/runtime-menu.ts';

const text = (words: number[]) =>
  String.fromCharCode(...words.flatMap((w) => [w >>> 24, (w >>> 16) & 255, (w >>> 8) & 255, w & 255]).filter(Boolean));

/** The calls the relay fixture rows logged since `after` (a log sequence number), in order: which service (its name starts with `prefix`) and its count. */
export const relayCalls = (prefix: string, log: { seq: number; kind: number; args: number[] }[], after = -1) =>
  ofKind(log as never, LOG_KIND.MOD_LOG)
    .filter((e) => e.seq > after)
    .map((e) => ({ seq: e.seq, who: text(e.args.slice(0, 4)), count: e.args[4]! }))
    .filter((c) => c.who.startsWith(prefix));
