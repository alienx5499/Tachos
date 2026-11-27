#!/usr/bin/env node
// Starts Flagsmith's MCP server next to the running stack, reads the loadtest flags through it,
// and checks that the agent policy (.mcp.json + .claude/settings.json) asks a human before any write.
// Read-only: it never calls a write tool.
//
// Needs the stack up, and an organisation API key in FLAGSMITH_API_KEY_localhost_18101 or FLAGSMITH_API_KEY
// (`set -a; . deploy/.cli.env; set +a`). Prints a transcript with no keys in it.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const DEPLOY = join(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = join(DEPLOY, '..');
const SERVER = 'flagsmith';
const ENV_NAME = 'loadtest';
// Same port Compose publishes: MCP_PORT from the shell, else deploy/.env, else the .env.example default.
const envFilePort = (() => {
  try {
    return readFileSync(join(DEPLOY, '.env'), 'utf8').match(/^MCP_PORT=(\d+)/m)?.[1];
  } catch {
    return undefined;
  }
})();
const url = process.env.FLAGSMITH_MCP_URL ?? `http://127.0.0.1:${process.env.MCP_PORT ?? envFilePort ?? 8001}/mcp`;
const key = process.env.FLAGSMITH_API_KEY_localhost_18101 || process.env.FLAGSMITH_API_KEY;
if (!key) fail('Set FLAGSMITH_API_KEY_localhost_18101 or FLAGSMITH_API_KEY (organisation API key)');

function fail(msg) {
  console.error(msg);
  process.exit(1);
}
const log = (...a) => console.log(...a);

let session;
let nextId = 1;
// One JSON-RPC message over Streamable HTTP. The server may answer as JSON or as an SSE stream.
async function rpc(method, params, { auth = true, notify = false } = {}) {
  const headers = { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream' };
  if (auth) headers.Authorization = `Api-Key ${key}`;
  if (session) headers['Mcp-Session-Id'] = session;
  const body = { jsonrpc: '2.0', method, params, ...(notify ? {} : { id: nextId++ }) };
  const res = await fetch(url, { method: 'POST', headers, body: JSON.stringify(body) });
  session = res.headers.get('mcp-session-id') ?? session;
  const text = await res.text();
  if (notify || !res.ok) return { status: res.status };
  const json = res.headers.get('content-type')?.includes('text/event-stream')
    ? text.split('\n').filter((l) => l.startsWith('data:')).map((l) => JSON.parse(l.slice(5))).find((m) => m.id !== undefined)
    : JSON.parse(text);
  if (json.error) fail(`${method}: ${json.error.message}`);
  return { status: res.status, result: json.result };
}

async function call(name, args) {
  const { result } = await rpc('tools/call', { name, arguments: args });
  assert.ok(!result.isError, `${name} failed: ${result.content?.[0]?.text}`);
  return JSON.parse(result.content[0].text);
}

log('== Start the server (pinned image, 127.0.0.1 only)');
execFileSync('docker', ['compose', '-f', 'compose.yml', '-f', 'compose.mcp.yml', 'up', '-d', '--no-deps', '--wait', 'flagsmith-mcp'], {
  cwd: DEPLOY,
  stdio: ['ignore', 'ignore', 'inherit'],
});
const health = await fetch(new URL('/health', url));
assert.equal(health.status, 200);
log(`GET /health -> ${health.status}`);

log('\n== No key, no access');
const anon = await rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'tachos-check', version: '0' } }, { auth: false });
assert.equal(anon.status, 401);
log(`initialize without Authorization -> ${anon.status}`);

log('\n== Handshake with the organisation key (sent as a header, never stored by the server)');
const init = await rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'tachos-check', version: '0' } });
log(`server: ${init.result.serverInfo.name} ${init.result.serverInfo.version}, protocol ${init.result.protocolVersion}`);
await rpc('notifications/initialized', undefined, { notify: true });
const { tools } = (await rpc('tools/list', {})).result;
const reads = tools.filter((t) => t.annotations?.readOnlyHint === true).map((t) => t.name);
const writes = tools.filter((t) => t.annotations?.readOnlyHint !== true).map((t) => t.name);
log(`tools: ${tools.length} (${reads.length} read-only, ${writes.length} write)`);

log(`\n== READ: flag state in the "${ENV_NAME}" environment`);
const orgs = await call('list_organizations', {});
// Paginated lists come as {results}; bare arrays come wrapped as {result} by the server.
const rows = (r) => r.results ?? r.result;
const org = rows(orgs)[0];
const projects = rows(await call('list_projects_in_organization', { id: org.id }));
const project = projects.find((p) => p.name === 'tachos') ?? projects[0];
const env = rows(await call('list_project_environments', { id: project.id })).find((e) => e.name === ENV_NAME);
assert.ok(env, `no "${ENV_NAME}" environment in project ${project.name}`);
const features = await call('list_project_features', { project_pk: project.id, environment: env.id });
log(`project "${project.name}", environment "${env.name}" (id ${env.id}):`);
for (const f of rows(features)) {
  const s = f.environment_feature_state;
  log(`  ${f.name}: enabled=${s?.enabled} feature_state_id=${s?.id}`);
}
assert.ok(rows(features).length > 0, 'no features returned');

log('\n== GATE: the agent policy asks a human before every write tool');
const mcp = JSON.parse(readFileSync(join(ROOT, '.mcp.json'), 'utf8')).mcpServers[SERVER];
assert.ok(!/Api-Key [^$]/.test(JSON.stringify(mcp)), '.mcp.json must read the key from the environment');
const { permissions, enabledMcpjsonServers } = JSON.parse(readFileSync(join(ROOT, '.claude/settings.json'), 'utf8'));
assert.ok(enabledMcpjsonServers.includes(SERVER));
const prefix = `mcp__${SERVER}__`;
for (const rule of permissions.allow) {
  assert.ok(rule.startsWith(prefix) && rule.length > prefix.length, `allow rule "${rule}" must name one tool`);
  assert.ok(reads.includes(rule.slice(prefix.length)), `allow rule "${rule}" is not a read-only tool`);
}
for (const w of writes) assert.ok(permissions.ask.includes(prefix + w), `write tool ${w} is not in permissions.ask`);
log(`allow (no prompt): ${permissions.allow.length} read-only tools`);
log(`ask (human yes first): all ${writes.length} write tools, including ${prefix}update_environment_feature_state`);
log('\nPASS');
