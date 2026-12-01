const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { App, kit } = require('./support');

// Zapier makes the verifier and the S256 challenge itself; this stands in for it, and fills the
// configuration's `{{...}}` the way a platform does, to see that what the app says is what
// the server accepts.
const oauth = App.authentication.oauth2Config;

const pkce = () => {
  const verifier = crypto.randomBytes(48).toString('base64url');
  const challenge = crypto.createHash('sha256').update(verifier).digest('base64url');
  return { verifier, challenge };
};

test('the sign-in the app describes works: authorize, consent, code, tokens, rotation', async () => {
  const ws = await kit.workspace();
  const { verifier, challenge } = pkce();
  const redirect = process.env.OAUTH_REDIRECT;
  const input = { state: 'zapier-state', redirect_uri: redirect };

  const params = Object.fromEntries(
    Object.entries(oauth.authorizeUrl.params).map(([k, v]) => [k, kit.fill(v, { inputData: input })]),
  );
  // The authorize address as the Zapier-built one would be, with the PKCE pair added.
  const authorize = new URL(oauth.authorizeUrl.url.replace('https://tracklet.tavren.app', kit.url()));
  for (const [k, v] of Object.entries({ ...params, code_challenge: challenge, code_challenge_method: 'S256' })) {
    authorize.searchParams.set(k, v);
  }
  const started = await fetch(authorize, { redirect: 'manual' });
  assert.equal(started.status, 303, await started.text());
  const request = new URL(started.headers.get('location')).searchParams.get('request');

  const back = await kit.consent(ws, request);
  assert.equal(`${back.origin}${back.pathname}`, redirect);
  assert.equal(back.searchParams.get('state'), 'zapier-state');
  const code = back.searchParams.get('code');

  const form = (spec, extra) =>
    Object.fromEntries(Object.entries(spec.body).map(([k, v]) => [k, kit.fill(v, extra)]));
  const tokenUrl = oauth.getAccessToken.url.replace('https://tracklet.tavren.app', kit.url());
  const exchange = await kit.send('POST', new URL(tokenUrl).pathname, {
    form: form(oauth.getAccessToken, { inputData: { ...input, code, code_verifier: verifier } }),
  });
  assert.equal(exchange.status, 200, JSON.stringify(exchange.data));
  assert.deepEqual(exchange.data.scope.split(' ').sort(), ['comment', 'read', 'webhooks', 'write']);
  assert.equal(exchange.data.token_type.toLowerCase(), 'bearer');

  // The connection test of the app, signed in with that token.
  const me = await kit.ok('GET', '/api/v1/me', { token: exchange.data.access_token });
  assert.equal(me.workspaces[0].id, ws.id);
  assert.equal(me.kind, 'oauth');

  // Zapier refreshes on a 401 and keeps the new refresh token: the old one must not be needed.
  const refreshed = await kit.send('POST', new URL(tokenUrl).pathname, {
    form: form(oauth.refreshAccessToken, { authData: { refresh_token: exchange.data.refresh_token } }),
  });
  assert.equal(refreshed.status, 200, JSON.stringify(refreshed.data));
  assert.notEqual(refreshed.data.refresh_token, exchange.data.refresh_token);
  assert.notEqual(refreshed.data.access_token, exchange.data.access_token);
  assert.equal((await kit.send('GET', '/api/v1/me', { token: exchange.data.access_token })).status, 401);
  await kit.ok('GET', '/api/v1/me', { token: refreshed.data.access_token });
});

test('the grant lets an automation subscribe and write, and be told of others only', async () => {
  const ws = await kit.workspace();
  const { verifier, challenge } = pkce();
  const authorize = new URL('/oauth/authorize', kit.url());
  for (const [k, v] of Object.entries({
    response_type: 'code',
    client_id: process.env.OAUTH_CLIENT_ID,
    redirect_uri: process.env.OAUTH_REDIRECT,
    scope: oauth.scope,
    code_challenge: challenge,
    code_challenge_method: 'S256',
  })) authorize.searchParams.set(k, v);
  const started = await fetch(authorize, { redirect: 'manual' });
  const request = new URL(started.headers.get('location')).searchParams.get('request');
  const back = await kit.consent(ws, request);
  const tokens = await kit.send('POST', '/oauth/token', {
    form: {
      grant_type: 'authorization_code',
      code: back.searchParams.get('code'),
      redirect_uri: process.env.OAUTH_REDIRECT,
      code_verifier: verifier,
      client_id: process.env.OAUTH_CLIENT_ID,
      client_secret: process.env.OAUTH_CLIENT_SECRET,
    },
  });
  const token = tokens.data.access_token;
  const target = await kit.receiver();
  try {
    await kit.ok('POST', '/api/v1/webhooks', { token, body: { url: target.url, events: ['issue'] } });
    await kit.ok('POST', '/api/v1/issues', { token, body: { team: 'ENG', title: 'From the app' } });
    await kit.asPerson(ws, 'POST', '/api/v1/issues', { team: 'ENG', title: 'From a person', workspace: ws.id });
    const got = await kit.until(() => target.got[0], { what: 'the delivery' });
    assert.equal(got.json.data.title, 'From a person');
    assert.equal(got.json.origin.kind, 'person');
    await kit.tick();
    assert.equal(target.got.length, 1);
  } finally {
    await target.close();
  }
});
