#!/usr/bin/env node
// Creates (or reuses) a separate `loadtest` environment with a demo flag, metric, experiment and
// Feature Health webhook, then writes the guard plan for it. Real experiments are never touched.
//
// Needs FLAGSMITH_API_URL (no /api/v1) and an organisation API key in FLAGSMITH_API_KEY.
// Prints one JSON line. The webhook URL is a credential, so it goes to a private file instead.

import { chmodSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ENV_NAME = 'loadtest';
const FLAG = 'tachos_demo_layout';
// Flagsmith's control is the flag's default value, reported under the reserved key `control`.
const DEFAULT_VALUE = 'current';
const CONTROL = 'control';
const CANDIDATE = 'new';
const METRIC_EVENT = 'lcp_ms';
const DEPLOY = join(dirname(fileURLToPath(import.meta.url)), '..');
const PLAN_FILE = join(DEPLOY, 'tachos.plan.loadtest.json');
const SECRET_FILE = join(DEPLOY, '.loadtest.env');
// The guard runs inside the Compose network, where Flagsmith is `flagsmith:8000`, not localhost.
const INTERNAL_BASE = process.env.WEBHOOK_INTERNAL_BASE ?? 'http://flagsmith:8000';

const base = (process.env.FLAGSMITH_API_URL ?? 'http://localhost:8000').replace(/\/$/, '');
const key = process.env.FLAGSMITH_API_KEY;
if (!key) fail('FLAGSMITH_API_KEY (organisation API key) is required');

function fail(msg) {
  console.error(msg);
  process.exit(1);
}

async function api(method, path, body) {
  const res = await fetch(`${base}/api/v1/${path.replace(/^\//, '')}`, {
    method,
    headers: { Authorization: `Api-Key ${key}`, 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) fail(`${method} ${path}: HTTP ${res.status} ${text.slice(0, 300)}`);
  if (!text) return null;
  // Unknown API paths return the dashboard HTML with 200.
  if (!(res.headers.get('content-type') ?? '').includes('application/json')) fail(`${method} ${path}: non-JSON reply (wrong API URL?)`);
  return JSON.parse(text);
}

const list = (page) => (page && Array.isArray(page.results) ? page.results : page);

const project = list(await api('GET', 'projects/'))[0];
const pid = project.id;

let env = list(await api('GET', `environments/?project=${pid}`)).find((e) => e.name === ENV_NAME);
env ??= await api('POST', 'environments/', { name: ENV_NAME, project: pid });
const envKey = env.api_key;

// Without a warehouse connection Flagsmith refuses SDK events for this environment (404).
const warehouses = list(await api('GET', `environments/${envKey}/warehouse-connections/`));
if (!warehouses.length) {
  await api('POST', `environments/${envKey}/warehouse-connections/`, {
    warehouse_type: 'postgres',
    name: 'Flagsmith database',
    config: { source: 'flagsmith_database' },
  });
}

let feature = list(await api('GET', `projects/${pid}/features/?search=${FLAG}`)).find((f) => f.name === FLAG);
feature ??= await api('POST', `projects/${pid}/features/`, {
  name: FLAG,
  type: 'MULTIVARIATE',
  initial_value: DEFAULT_VALUE,
  description: 'Load-test demo flag for Tachos (simulated traffic only).',
  multivariate_options: [{ type: 'unicode', string_value: CANDIDATE, key: CANDIDATE, default_percentage_allocation: 0 }],
});

// Feature create ignores option keys, and options without a key are not counted as exposures.
// PATCH needs `feature` and `default_percentage_allocation`: without them Flagsmith 2.294 answers 500.
for (const o of feature.multivariate_options) {
  if (o.key) continue;
  await api('PATCH', `projects/${pid}/features/${feature.id}/mv-options/${o.id}/`, {
    feature: feature.id,
    key: o.string_value,
    default_percentage_allocation: o.default_percentage_allocation ?? 0,
  });
  o.key = o.string_value;
}
const optionId = Object.fromEntries(feature.multivariate_options.map((o) => [o.key, o.id]));

let metric = list(await api('GET', `environments/${envKey}/experiment-metrics/`)).find((m) => m.definition?.event === METRIC_EVENT);
metric ??= await api('POST', `environments/${envKey}/experiment-metrics/`, {
  name: 'LCP (ms)',
  aggregation: 'mean',
  direction: 'down',
  definition: { version: 1, event: METRIC_EVENT },
  description: 'Largest Contentful Paint, simulated load test',
});

let exp = list(await api('GET', `environments/${envKey}/experiments/`)).find(
  (x) => ['running', 'created'].includes(x.status) && x.feature?.name === FLAG,
);
exp ??= await api('POST', `environments/${envKey}/experiments/`, {
  feature: feature.id,
  name: 'Load test: new render path',
  hypothesis: 'The new render path keeps p75 LCP within 500 ms of the current one (simulated)',
  metrics: [{ metric: metric.id, expected_direction: 'decrease' }],
  experiment_rollout: {
    enabled: true,
    rollout_percentage: 100,
    feature_state_value: { type: 'string', value: DEFAULT_VALUE },
    // The remaining 50% gets the default value, which Flagsmith counts as control.
    multivariate_feature_state_values: [{ multivariate_feature_option: optionId[CANDIDATE], percentage_allocation: 50 }],
    audience: { match: 'any', segment_ids: [] },
  },
});
if (exp.status === 'created') await api('POST', `environments/${envKey}/experiments/${exp.id}/start/`);

let hook = list(await api('GET', `projects/${pid}/feature-health/providers/`)).find((p) => p.name.toLowerCase() === 'webhook');
hook ??= await api('POST', `projects/${pid}/feature-health/providers/`, { name: 'Webhook' });
const hookUrl = new URL(hook.webhook_url);
const internalHook = INTERNAL_BASE.replace(/\/$/, '') + hookUrl.pathname;

const now = new Date();
now.setUTCMilliseconds(0);
const iso = (d) => d.toISOString().replace('.000Z', 'Z');
writeFileSync(
  PLAN_FILE,
  `${JSON.stringify(
    {
      hypothesis: 'Simulated load test: the new render path keeps p75 LCP within 500 ms',
      flag: FLAG,
      environment_key: envKey,
      environment_label: ENV_NAME,
      control: CONTROL,
      variants: [CONTROL, CANDIDATE],
      weights: [50, 50],
      min_per_arm: 300,
      start_at: iso(new Date(now.getTime() - 5 * 60_000)),
      stop_at: iso(new Date(now.getTime() + 2 * 86_400_000)),
      guardrail_p75_regression_ms: 500,
    },
    null,
    2,
  )}\n`,
);
writeFileSync(SECRET_FILE, `HEALTH_WEBHOOK_URL=${internalHook}\n`, { mode: 0o600 });
chmodSync(SECRET_FILE, 0o600);

console.log(JSON.stringify({ environment_key: envKey, experiment_id: exp.id, flag: FLAG, webhook_saved_to: SECRET_FILE, plan_file: PLAN_FILE }));
