// What the connectors' tests share: a real Tracklet server (started by scripts/connectors_test.sh,
// found in TRACKLET_URL), a workspace with a person and a key, and a receiver for hooks.
const http = require('node:http');
const crypto = require('node:crypto');

const url = () => (process.env.TRACKLET_URL || '').replace(/\/+$/, '');

function needServer() {
  if (!url()) {
    throw new Error('set TRACKLET_URL to a running server (scripts/connectors_test.sh starts one)');
  }
}

async function send(method, path, { token, body, form } = {}) {
  const headers = {};
  if (token) headers.authorization = `Bearer ${token}`;
  let payload;
  if (form) {
    headers['content-type'] = 'application/x-www-form-urlencoded';
    payload = new URLSearchParams(form).toString();
  } else if (body !== undefined) {
    headers['content-type'] = 'application/json';
    payload = JSON.stringify(body);
  }
  const response = await fetch(`${url()}${path}`, { method, headers, body: payload, redirect: 'manual' });
  const text = await response.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  return { status: response.status, data, headers: response.headers };
}

async function ok(method, path, options) {
  const r = await send(method, path, options);
  if (r.status !== 200) throw new Error(`${method} ${path}: ${r.status} ${JSON.stringify(r.data)}`);
  return r.data;
}

/** A fresh workspace "acme-<n>" with team ENG, its owner's session, and an automation key. */
async function workspace(label = 'acme') {
  needServer();
  const n = `${Date.now().toString(36)}${crypto.randomBytes(2).toString('hex')}`;
  const login = await ok('POST', '/auth/dev-login', { body: { email: `${label}-${n}@example.test` } });
  const person = login.session_token;
  const made = await ok('POST', '/workspaces', {
    token: person,
    body: { name: 'Acme', slug: `${label}-${n}`, team_name: 'Eng', team_key: 'ENG' },
  });
  const key = await ok('POST', `/workspaces/${made.id}/tokens`, {
    token: person,
    body: { name: 'connector test', scopes: 'read write comment webhooks' },
  });
  return { id: made.id, team: made.team_id, person, key: key.token, n, email: `${label}-${n}@example.test` };
}

/** Does `fn` in a person's name: what a human does, so a key's hooks hear it. */
const asPerson = (ws, method, path, body) => ok(method, path, { token: ws.person, body });

/** A local address that records what it is sent. */
async function receiver(answer = 200) {
  const got = [];
  const state = { answer };
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => {
      const raw = Buffer.concat(chunks);
      got.push({ headers: req.headers, raw, json: JSON.parse(raw.toString() || 'null') });
      res.statusCode = state.answer;
      res.end();
    });
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}/hook`,
    got,
    state,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}

/** How often the server sends hooks: `WEBHOOK_PERIOD_MS`, as the server under test was given. */
const PERIOD_MS = Number(process.env.WEBHOOK_PERIOD_MS) || 5000;

/** Waits (the server sends hooks every period) until `check` gives something. */
async function until(check, { seconds = 20, what = 'it' } = {}) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() > end) throw new Error(`gave up waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 300));
  }
}

/**
 * Lets the server's hook job (every period) look at what happened so far. Changes made to one
 * item within one look are one event, so a test that wants a "create" and then an "update"
 * waits between them.
 */
const tick = () => new Promise((r) => setTimeout(r, PERIOD_MS + 1000));

/** `sha256=<hex>` of `raw` signed with `secret`, as Tracklet signs a delivery. */
const signature = (secret, raw) => `sha256=${crypto.createHmac('sha256', secret).update(raw).digest('hex')}`;

module.exports = { url, send, ok, workspace, asPerson, receiver, until, tick, signature };

/** Zapier's `{{...}}` in a config value, with what a platform fills in. */
const fill = (value, { inputData = {}, authData = {} } = {}) =>
  String(value).replace(/\{\{\s*([^}]+?)\s*\}\}/g, (_, path) => {
    const [scope, ...rest] = path.split('.');
    if (path.startsWith('process.env.')) return process.env[path.slice('process.env.'.length).replace('CLIENT_', 'OAUTH_CLIENT_')] || '';
    const from = path.startsWith('bundle.inputData.') ? inputData : path.startsWith('bundle.authData.') ? authData : {};
    const key = rest[rest.length - 1];
    return scope === 'bundle' ? (from[key] ?? '') : '';
  });

/**
 * Signs a person in to the web app and answers the consent screen for `request`, as a browser
 * does: the address the browser is sent back to, with the code.
 */
async function consent(ws, request, scopes) {
  const r = await fetch(`${url()}/api/web/auth/dev`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-tracklet-web': '1' },
    body: JSON.stringify({ email: ws.email }),
  });
  if (r.status !== 200) throw new Error(`web sign-in: ${r.status}`);
  const cookie = r.headers.get('set-cookie').split(';')[0];
  const answer = await fetch(`${url()}/api/web/oauth/requests/${request}/approve`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-tracklet-web': '1', cookie },
    body: JSON.stringify({ workspace_id: ws.id, ...(scopes ? { scopes } : {}) }),
  });
  const body = await answer.json();
  if (answer.status !== 200) throw new Error(`approve: ${answer.status} ${JSON.stringify(body)}`);
  return new URL(body.redirect_to);
}

module.exports.fill = fill;
module.exports.consent = consent;
