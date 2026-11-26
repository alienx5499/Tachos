#!/usr/bin/env node
// Sends SIMULATED visits to the `loadtest` environment: one exposure per visitor, then 1-4 page views
// each with an LCP. The candidate arm is made slower on purpose so the guard has something to catch.
// Every identifier starts with `sim-` and every event carries `"simulated": true`.
//
//   node simulate.mjs --env-key <loadtest key> [--visitors 400] [--slow-ms 800] [--seed 7]

import { parseArgs } from 'node:util';

const FLAG = 'tachos_demo_layout';
// `control` is Flagsmith's reserved key for visitors who got the flag's default value.
const ARMS = ['control', 'new'];

const { values: a } = parseArgs({
  options: {
    'env-key': { type: 'string' },
    api: { type: 'string', default: process.env.FLAGSMITH_API_URL ?? 'http://localhost:8000' },
    visitors: { type: 'string', default: '400' },
    'slow-ms': { type: 'string', default: '800' },
    seed: { type: 'string', default: '7' },
  },
});
if (!a['env-key']) {
  console.error('--env-key is required');
  process.exit(2);
}
const perArm = Number(a.visitors);
const slowMs = Number(a['slow-ms']);
const seed = Number(a.seed);

// Seeded so a run can be repeated exactly.
function mulberry32(s) {
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rnd = mulberry32(seed);
const normal = () => Math.sqrt(-2 * Math.log(1 - rnd())) * Math.cos(2 * Math.PI * rnd());
const logNormal = (sigma) => Math.exp(sigma * normal());
const id = () => Array.from({ length: 4 }, () => Math.floor(rnd() * 2 ** 32).toString(16).padStart(8, '0')).join('');

function* visits() {
  const now = Date.now();
  for (const arm of ARMS) {
    for (let i = 0; i < perArm; i++) {
      const vid = `sim-${id()}`;
      const device = logNormal(0.35); // this visitor's own speed: their page views are correlated
      yield { event: '$flag_exposure', feature_name: FLAG, identifier: vid, value: arm, timestamp: now, metadata: { simulated: true } };
      const views = 1 + Math.floor(rnd() * 4);
      for (let v = 0; v < views; v++) {
        const pv = id();
        const lcp = Math.min(10_000, 1800 * device * logNormal(0.25) + (arm === 'new' ? slowMs : 0));
        yield { event: 'page_view', identifier: vid, value: 1, timestamp: now + 1, metadata: { pv, flag: FLAG, variant: arm, simulated: true } };
        yield { event: 'lcp_ms', identifier: vid, value: Math.round(lcp * 10) / 10, timestamp: now + 2, metadata: { pv, simulated: true } };
      }
    }
  }
}

const events = [...visits()];
for (let i = 0; i < events.length; i += 200) {
  const res = await fetch(`${a.api.replace(/\/$/, '')}/api/v1/events/`, {
    method: 'POST',
    headers: { 'X-Environment-Key': a['env-key'], 'Content-Type': 'application/json' },
    body: JSON.stringify({ events: events.slice(i, i + 200) }),
  });
  if (!res.ok) {
    console.error(`events POST failed: HTTP ${res.status} ${(await res.text()).slice(0, 200)}`);
    process.exit(1);
  }
}
const pageViews = events.filter((e) => e.event === 'page_view').length;
console.log(JSON.stringify({ simulated: true, visitors_per_arm: perArm, page_views: pageViews, events: events.length, slow_ms: slowMs, seed }));
