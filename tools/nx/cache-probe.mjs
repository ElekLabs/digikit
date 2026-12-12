// Which task hashes (one per stdin line) the shared remote cache holds: a read-only GET of /v1/cache/<hash>. Run through
// `remote-cache.mjs exec --access ro --no-start`, which sets the server and token only when the server answers; without them nothing is
// reported present. Prints one line per hash, `hit <hash>` or `miss <hash>`; a hash it could not ask about gets no line (unknown). The
// probes run in parallel under one overall bound; after the first 3 timeouts the rest are left unknown and one line says the status is partial.
const server = process.env.NX_SELF_HOSTED_REMOTE_CACHE_SERVER;
const token = process.env.NX_SELF_HOSTED_REMOTE_CACHE_ACCESS_TOKEN;
const CONCURRENCY = 8;
const EACH_MS = 5000;
const OVERALL_MS = 30000;
const MAX_TIMEOUTS = 3;
if (server && token) {
  let input = '';
  for await (const chunk of process.stdin) input += chunk;
  const queue = input.split('\n').filter(Boolean);
  const total = queue.length;
  const overall = AbortSignal.timeout(OVERALL_MS);
  let timeouts = 0;
  let answered = 0;
  const worker = async () => {
    while (queue.length && timeouts < MAX_TIMEOUTS && !overall.aborted) {
      const hash = queue.shift();
      try {
        const res = await fetch(`${server}/v1/cache/${hash}`, {
          headers: { Authorization: `Bearer ${token}` },
          signal: AbortSignal.any([overall, AbortSignal.timeout(EACH_MS)]),
        });
        answered++;
        console.log(`${res.ok ? 'hit' : 'miss'} ${hash}`);
        await res.body?.cancel();
      } catch {
        timeouts++;
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, total) }, worker));
  if (answered < total)
    console.error(`test:subset: remote cache status is partial: ${answered} of ${total} answered, the rest unknown`);
} else console.error('test:subset: shared remote cache not answering; hits are the local cache only');
