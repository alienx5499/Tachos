#!/usr/bin/env node
// Checks that the public edge serves only what an SDK and the Tachos collector need.
//
//   node deploy/edge/check.mjs [--edge http://localhost:8088] [--env-key <client key>]
//
// Without --env-key the client key comes from deploy/tachos.plan.loadtest.json (written by demo.sh).
// Run it against a stack you own: the last check trips the edge's rate limit for a moment.

import { readFileSync } from 'node:fs';
import http from 'node:http';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const { values: a } = parseArgs({
  options: {
    edge: { type: 'string', default: `http://localhost:${process.env.EDGE_PORT ?? '8088'}` },
    'env-key': { type: 'string' },
  },
});
const edge = new URL(a.edge);
const envKey =
  a['env-key'] ??
  JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', 'tachos.plan.loadtest.json'), 'utf8'))
    .environment_key;

// node:http sends the path exactly as written, so dot segments reach nginx unnormalised.
const agent = new http.Agent({ keepAlive: true, maxSockets: 64 });
function request(method, path, { headers = {}, body } = {}) {
  return new Promise((resolve, reject) => {
    const req = http.request({ host: edge.hostname, port: edge.port, method, path, headers, agent }, (res) => {
      res.resume();
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers }));
    });
    req.on('error', reject);
    req.end(body);
  });
}

let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : `  (${detail})`}`);
}

const health = await request('GET', '/health');
check('GET /health is 200', health.status === 200, health.status);
check('X-Content-Type-Options: nosniff', health.headers['x-content-type-options'] === 'nosniff', health.headers['x-content-type-options']);
check('Referrer-Policy: no-referrer', health.headers['referrer-policy'] === 'no-referrer', health.headers['referrer-policy']);
check('X-Frame-Options: DENY', health.headers['x-frame-options'] === 'DENY', health.headers['x-frame-options']);
check('Server header has no version', !/\d/.test(health.headers.server ?? ''), health.headers.server);

const hidden = [
  '/',
  '/login',
  '/admin/',
  '/api/v1/docs/',
  '/api/v1/swagger.json',
  '/api/v1/organisations/',
  '/api/v1/projects/',
  '/api/v1/environment-document/',
  '/api/v1/flags/../environment-document/',
  '/api/v1/flags/%2e%2e/environment-document/',
  '/api/v1/flags/%2e%2e/%2e%2e/admin/',
  '/metrics',
  '/health/',
];
for (const path of hidden) {
  const r = await request('GET', path);
  check(`GET ${path} is 404`, r.status === 404, r.status);
}

for (const [method, path] of [
  ['DELETE', '/api/v1/flags/'],
  ['PUT', '/api/v1/identities/'],
  ['PATCH', '/api/v1/flags/'],
  ['GET', '/api/v1/events/'],
  ['DELETE', '/api/v1/events/'],
]) {
  const r = await request(method, path);
  check(`${method} ${path} is refused`, r.status === 403 || r.status === 405, r.status);
}

const flags = await request('GET', '/api/v1/flags/', { headers: { 'X-Environment-Key': envKey } });
check('GET /api/v1/flags/ with the client key is 200', flags.status === 200, flags.status);

// The browser collector's form: text/plain body and the key in ?k=, so no CORS preflight.
const event = JSON.stringify({
  events: [{ event: 'edge_check', identifier: 'sim-edge-check', value: 1, timestamp: Date.now(), metadata: { simulated: true } }],
});
const sent = await request('POST', `/api/v1/events/?k=${encodeURIComponent(envKey)}`, {
  headers: { 'Content-Type': 'text/plain;charset=UTF-8' },
  body: event,
});
check('POST /api/v1/events/ as a simple request is accepted', sent.status >= 200 && sent.status < 300, sent.status);

// Refused methods still count against the limit, so this trips it without loading Flagsmith.
const burst = await Promise.all(Array.from({ length: 1500 }, () => request('DELETE', '/api/v1/flags/')));
const limited = burst.filter((r) => r.status === 429).length;
check('a burst of 1500 requests gets 429s', limited > 0, `${limited} of 1500`);

agent.destroy();
console.log(failed ? `\n${failed} edge check(s) failed` : '\nall edge checks passed');
process.exit(failed ? 1 : 0);
