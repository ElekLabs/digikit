// The dashboard server: plain node:http on 127.0.0.1. `/` and its assets from status/web/, `/api/snapshot` the latest
// snapshot, `/api/stream` server-sent events (one per sample), `/api/history?minutes=N` the buffer. Read-only.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { MAX_MINUTES } from './sampler.mjs';

export const HOST = '127.0.0.1';
export const PORTS = { from: 4700, to: 4799 };
const WEB = path.join(path.dirname(fileURLToPath(import.meta.url)), 'web');
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
};

// `minutes` of /api/history?minutes=N: a whole number from 1 to 240, 30 when absent or bad.
export const parseMinutes = (value) => {
  const n = Number(value);
  return Number.isInteger(n) && n >= 1 ? Math.min(n, MAX_MINUTES) : 30;
};

export const createHandler = ({ sampler, webDir = WEB }) => {
  const json = (res, status, body) => {
    res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store' });
    res.end(JSON.stringify(body));
  };
  return (req, res) => {
    const url = new URL(req.url ?? '/', `http://${HOST}`);
    if (req.method !== 'GET') return json(res, 405, { error: 'read-only' });
    if (url.pathname === '/api/snapshot') {
      const latest = sampler.latest();
      return latest ? json(res, 200, latest) : json(res, 503, { error: 'no sample yet' });
    }
    if (url.pathname === '/api/history')
      return json(res, 200, sampler.history(parseMinutes(url.searchParams.get('minutes'))));
    if (url.pathname === '/api/stream') {
      res.writeHead(200, {
        'content-type': 'text/event-stream',
        'cache-control': 'no-store',
        connection: 'keep-alive',
      });
      const send = (sample) => res.write(`data: ${JSON.stringify(sample)}\n\n`);
      res.write(': connected\n\n');
      const off = sampler.subscribe(send);
      const beat = setInterval(() => res.write(': keep-alive\n\n'), 15_000);
      req.on('close', () => {
        off();
        clearInterval(beat);
      });
      return undefined;
    }
    const name = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    if (/^[\w.-]+$/.test(name) && TYPES[path.extname(name)]) {
      try {
        const body = fs.readFileSync(path.join(webDir, name));
        res.writeHead(200, { 'content-type': TYPES[path.extname(name)], 'cache-control': 'no-store' });
        return res.end(body);
      } catch {
        // falls through to the 404
      }
    }
    return json(res, 404, { error: 'not found' });
  };
};

// Listens on `port`, or on the first free port of PORTS. Resolves with the server and its port.
export const listen = (handler, port, ports = PORTS) =>
  new Promise((resolve, reject) => {
    const candidates = port ? [port] : Array.from({ length: ports.to - ports.from + 1 }, (_, i) => ports.from + i);
    const attempt = (i) => {
      const server = http.createServer(handler);
      server.once('error', (error) => {
        if (error.code === 'EADDRINUSE' && i + 1 < candidates.length) attempt(i + 1);
        else reject(error);
      });
      server.listen(candidates[i], HOST, () => resolve({ server, port: candidates[i] }));
    };
    attempt(0);
  });
