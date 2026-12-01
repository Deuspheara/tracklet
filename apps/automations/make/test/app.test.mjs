import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { API, BASE, REDIRECT, SCOPES, base, connection, modules, rpcs, sections, webhooks } from '../src/app.mjs';
import { KINDS, createApp, mockClient } from '../src/upload.mjs';

const openapi = JSON.parse(readFileSync(new URL('../../../../docs/api/v1.openapi.json', import.meta.url), 'utf8'));
const choices = { audience: 'a', connectionType: 'oauth', webhookType: 'web', typeIds: { action: 4, search: 9, instant: 10, universal: 12 } };

/** An address of a request as the OpenAPI file writes it: `{{...}}` segments are path parameters. */
const described = (url) => `/api/v1${url.replace(/\{\{[^}]*\}\}/g, '{id}').replace(/\/+$/, '')}`;
const find = (url, method) => {
  const path = described(url);
  const candidates = Object.keys(openapi.paths).filter(
    (p) => p.replace(/\{[^}]+\}/g, '{id}') === path,
  );
  return candidates.some((p) => openapi.paths[p][method.toLowerCase()]);
};

const requests = () => {
  const out = [];
  for (const [name, m] of Object.entries(modules)) {
    if (m.kind === 'universal' || m.kind === 'instant') continue;
    out.push({ where: `module ${name}`, url: m.api.url, method: m.api.method });
  }
  for (const [name, r] of Object.entries(rpcs)) out.push({ where: `rpc ${name}`, url: r.api.url, method: r.api.method });
  for (const [name, w] of Object.entries(webhooks)) {
    out.push({ where: `webhook ${name} attach`, url: w.attach.url, method: w.attach.method });
    out.push({ where: `webhook ${name} detach`, url: w.detach.url, method: w.detach.method });
  }
  out.push({ where: 'connection info', url: connection.api.info.url.replace(API, ''), method: 'GET' });
  return out;
};

test('every address the app calls is in the described public API', () => {
  for (const r of requests()) assert.ok(find(r.url, r.method), `${r.where}: ${r.method} ${r.url}`);
});

test('every select that names a remote procedure names one that exists', () => {
  const used = new Set();
  const walk = (value) => {
    if (typeof value === 'string' && value.startsWith('rpc://')) used.add(value.slice(6));
    else if (value && typeof value === 'object') Object.values(value).forEach(walk);
  };
  for (const m of Object.values(modules)) walk([m.expect, m.parameters]);
  for (const w of Object.values(webhooks)) walk(w.parameters);
  assert.ok(used.size >= 5);
  for (const name of used) assert.ok(rpcs[name], `rpc://${name}`);
});

test('modules cover every kind, instant ones have their webhook, and the samples fit the interface', () => {
  assert.deepEqual([...new Set(Object.values(modules).map((m) => m.kind))].sort(), [...KINDS].sort());
  for (const [name, m] of Object.entries(modules)) {
    if (m.kind === 'instant') assert.ok(webhooks[m.webhook], `${name} needs webhook ${m.webhook}`);
    const names = m.interface.map((f) => f.name);
    assert.equal(new Set(names).size, names.length, `${name}: interface names are unique`);
    for (const key of Object.keys(m.samples)) assert.ok(names.includes(key), `${name}: sample key ${key} is in the interface`);
    for (const field of m.expect) assert.ok(field.name && field.type, `${name}: a field has a name and a type`);
    const required = m.expect.filter((f) => f.required).map((f) => f.name);
    assert.equal(new Set(required).size, required.length);
  }
  // Searches have a limit, as Make's review asks.
  for (const m of Object.values(modules).filter((m) => m.kind === 'search')) {
    assert.ok(m.expect.some((f) => f.name === 'limit'), `${m.label} has a Limit`);
  }
  assert.equal(Object.values(modules).filter((m) => m.kind === 'universal').length, 1);
});

test('the sign-in is OAuth with PKCE S256, the secret only from common data, the redirect Make\'s', () => {
  const { authorize, token, refresh, info } = connection.api;
  assert.equal(authorize.qs.code_challenge_method, 'S256');
  assert.match(authorize.qs.code_challenge, /base64url\(sha256\(temp\.code_verifier/);
  // The server wants 43 to 128 characters; a UUID has 36, two have 72.
  assert.equal(authorize.temp.code_verifier, '{{uuid}}{{uuid}}');
  assert.equal(authorize.qs.redirect_uri, '{{oauth.makeRedirectUri}}');
  assert.equal(REDIRECT, 'https://www.make.com/oauth/cb/app');
  assert.equal(token.body.code_verifier, '{{temp.code_verifier}}');
  assert.equal(token.body.grant_type, 'authorization_code');
  assert.equal(token.type, 'urlencoded');
  assert.equal(refresh.body.grant_type, 'refresh_token');
  assert.equal(refresh.body.refresh_token, '{{data.refreshToken}}');
  assert.match(refresh.response.data.refreshToken, /ifempty\(body\.refresh_token, data\.refreshToken\)/);
  for (const step of [authorize.qs, token.body, refresh.body]) {
    for (const [k, v] of Object.entries(step)) {
      if (k.startsWith('client_')) assert.match(v, /^\{\{common\.client(Id|Secret)\}\}$/, k);
    }
  }
  assert.ok(info.url.startsWith(API));
  assert.deepEqual(authorize.qs.scope.split(' ').sort(), SCOPES.split(' ').sort());
  assert.deepEqual(Object.keys(connection.scopes).sort(), SCOPES.split(' ').sort());
  assert.ok(base.baseUrl.startsWith('https://') && base.baseUrl.startsWith(BASE));
  assert.ok(base.log.sanitize.includes('request.headers.authorization'));
  // Nothing secret is written into a section.
  const all = JSON.stringify(sections());
  assert.doesNotMatch(all, /tlas_|tlac_|tlwh_/);
});

test('a webhook subscribes with the filters of its parameters and removes exactly its own subscription', () => {
  for (const [name, w] of Object.entries(webhooks)) {
    assert.equal(w.attach.method, 'POST');
    assert.equal(w.attach.body.url, '{{webhook.url}}');
    assert.equal(w.attach.body.events.length, 1, name);
    assert.equal(w.attach.response.data.externalHookId, '{{body.id}}');
    assert.equal(w.detach.url, '/webhooks/{{webhook.externalHookId}}');
    assert.equal(w.detach.method, 'DELETE');
    assert.ok(w.detach.response.valid.condition.includes('404'));
  }
  assert.equal(webhooks.issues.attach.body.changed, "{{if(parameters.statusChanged, 'state_id', '')}}");
  assert.equal(webhooks.projects.attach.body.status, '{{parameters.status}}');
});

test('every section is JSON that reads back as what was meant', () => {
  const all = sections();
  const check = (text) => {
    assert.ok(text.endsWith('\n'));
    return JSON.parse(text);
  };
  check(all.base);
  Object.values(all.connection).forEach(check);
  for (const r of Object.values(all.rpcs)) [r.api, r.parameters].forEach(check);
  for (const w of Object.values(all.webhooks)) [w.api, w.parameters, w.attach, w.detach].forEach(check);
  for (const m of Object.values(all.modules)) [m.api, m.parameters, m.expect, m.interface, m.samples].forEach(check);
  assert.deepEqual(JSON.parse(all.modules.createIssue.api).body.team, '{{parameters.team}}');
});

test('the upload writes everything, in order, and reads each section back', async () => {
  const client = mockClient();
  const report = await createApp(client, choices);
  assert.equal(report.ok, true, JSON.stringify(report.steps.at(-1)));
  const names = report.steps.map((s) => s.name);
  assert.ok(names.indexOf('app.private') < names.indexOf('base.readback'));
  assert.ok(names.indexOf('connection.create') < names.indexOf('rpc.listTeams'));
  assert.ok(names.indexOf('rpc.listTeams') < names.indexOf('module.createIssue'));
  const all = sections();
  for (const m of Object.keys(all.modules)) assert.ok(names.includes(`module.${m}`), m);
  for (const w of Object.keys(all.webhooks)) assert.ok(names.includes(`webhook.${w}`), w);
});

test('the upload asks for what is the account\'s to say and stops at the first problem', async () => {
  const lacking = await createApp(mockClient(), { ...choices, typeIds: { action: 4 } });
  assert.equal(lacking.ok, false);
  assert.match(lacking.steps.at(-1).detail, /type id of search/);
  // Nothing was created.
  const client = mockClient();
  await createApp(client, { ...choices, typeIds: {} });
  assert.equal(client.store.size, 0);

  // An app Make does not confirm as private gets nothing written.
  const open = mockClient();
  open.apps.get = async (name, version) => ({ name, version, public: true });
  const stopped = await createApp(open, choices);
  assert.equal(stopped.ok, false);
  assert.match(stopped.steps.at(-1).detail, /private/);
  assert.equal(open.store.size, 0);

  // A section that Make stores differently is not taken as written.
  const odd = mockClient();
  const get = odd.apps.getSection;
  odd.apps.getSection = async (...args) => `${await get(...args)} `;
  const differs = await createApp(odd, choices);
  assert.equal(differs.ok, false);
  assert.match(differs.steps.at(-1).detail, /differs/);
  assert.ok(!differs.steps.some((s) => s.name.startsWith('connection')));

  // A failing call says its status and nothing it was sent.
  const failing = mockClient();
  failing.modules.create = async () => {
    throw Object.assign(new Error('secret body'), { statusCode: 403 });
  };
  const refused = await createApp(failing, choices);
  assert.equal(refused.ok, false);
  assert.equal(refused.steps.at(-1).detail, 'HTTP 403');
});
