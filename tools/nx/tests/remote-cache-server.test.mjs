import { describe, expect, it } from 'vitest';
import { findServer } from '../remote-cache-home.mjs';

const SERVER = 'node /repo/tools/nx/cache-server/server.mjs --config c.json';
const commands = { 32091: SERVER, 98220: '', 4242: 'vim notes.txt' };
const commandOf = (pid) => commands[pid] ?? '';

describe('finding the cache server', () => {
  it('trusts the pid file while its pid is the server', () => {
    expect(findServer({ pidText: '32091\n', port: 1, commandOf, listeners: () => [] })).toEqual({
      pid: '32091',
      source: 'pid file',
    });
  });
  it('finds the server by port when the pid file names a dead process or another program', () => {
    const listeners = () => ['4242', '32091'];
    expect(findServer({ pidText: '98220', port: 7, commandOf, listeners })).toEqual({ pid: '32091', source: 'port 7' });
    expect(findServer({ pidText: '4242', port: 7, commandOf, listeners })).toEqual({ pid: '32091', source: 'port 7' });
  });
  it('reports no server when neither the file nor the port has one of ours', () => {
    expect(findServer({ pidText: 'junk', port: 7, commandOf, listeners: () => ['4242'] })).toBeNull();
    expect(findServer({ pidText: null, port: 7, commandOf, listeners: () => [] })).toBeNull();
  });
});
