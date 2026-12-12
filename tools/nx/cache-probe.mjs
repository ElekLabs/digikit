// Which task hashes (one per stdin line) the shared remote cache holds: a read-only GET of /v1/cache/<hash>. Run through
// `remote-cache.mjs exec --access ro --no-start`, which sets the server and token only when the server answers; without them nothing is
// reported present. Prints the present hashes, one per line.
const server = process.env.NX_SELF_HOSTED_REMOTE_CACHE_SERVER;
const token = process.env.NX_SELF_HOSTED_REMOTE_CACHE_ACCESS_TOKEN;
if (server && token) {
  let input = '';
  for await (const chunk of process.stdin) input += chunk;
  for (const hash of input.split('\n').filter(Boolean)) {
    const res = await fetch(`${server}/v1/cache/${hash}`, {
      headers: { Authorization: `Bearer ${token}` },
      signal: AbortSignal.timeout(5000),
    }).catch(() => null);
    if (res?.ok) console.log(hash);
    await res?.body?.cancel();
  }
} else console.error('test:subset: shared remote cache not answering; hits are the local cache only');
