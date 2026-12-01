const test = require('node:test');
const assert = require('node:assert/strict');
const { App, tester, bundle, kit } = require('./support');

const run = (path, ws, input, extra) => tester(path(App), bundle(ws, input, extra));

test('the connection test names the workspace and the person', async () => {
  const ws = await kit.workspace();
  const me = await tester(App.authentication.test, bundle(ws));
  assert.equal(me.workspaces[0].name, 'Acme');
  const label = App.authentication.connectionLabel(null, { inputData: me });
  assert.match(label, /^Acme · .+/);
});

test('the OAuth configuration is what the server needs of a client', () => {
  const oauth = App.authentication.oauth2Config;
  assert.equal(oauth.enablePkce, true);
  assert.equal(oauth.autoRefresh, true);
  assert.equal(oauth.getAccessToken.body.code_verifier, '{{bundle.inputData.code_verifier}}');
  assert.equal(oauth.getAccessToken.headers['Content-Type'], 'application/x-www-form-urlencoded');
  assert.equal(oauth.getAccessToken.body.grant_type, 'authorization_code');
  assert.equal(oauth.refreshAccessToken.body.grant_type, 'refresh_token');
  // Every scope a trigger and an action need.
  for (const scope of ['read', 'write', 'comment', 'webhooks']) {
    assert.ok(oauth.scope.split(' ').includes(scope), scope);
    assert.ok(oauth.authorizeUrl.params.scope.split(' ').includes(scope), scope);
  }
  for (const url of [oauth.authorizeUrl.url, oauth.getAccessToken.url, oauth.refreshAccessToken.url]) {
    assert.ok(url.startsWith('https://'), url);
  }
});

test('actions create, update, move and comment on an issue, and find it again', async () => {
  const ws = await kit.workspace();
  const made = await tester(App.creates.create_issue.operation.perform, bundle(ws, {
    team: 'ENG',
    title: 'Crash on start',
    description: 'It **crashes**.',
    priority: '2',
    due_date: '2026-12-24T09:00:00.000Z',
  }));
  assert.equal(made.identifier, 'ENG-1');
  assert.equal(made.issue_id, made.id);
  assert.equal(made.priority, 2);
  assert.equal(made.due_date, '2026-12-24');
  assert.equal(made.state_name, 'Todo');

  const renamed = await tester(App.creates.update_issue.operation.perform, bundle(ws, {
    issue: 'ENG-1',
    title: 'Crash on start (renamed)',
    priority: '',
  }));
  assert.equal(renamed.title, 'Crash on start (renamed)');
  assert.equal(renamed.priority, 2, 'what is left empty stays');

  const moved = await tester(App.creates.change_issue_status.operation.perform, bundle(ws, {
    issue: 'ENG-1',
    state: 'Done',
  }));
  assert.equal(moved.state_name, 'Done');

  const comment = await tester(App.creates.create_comment.operation.perform, bundle(ws, {
    issue: 'ENG-1',
    body: 'Seen it too.',
  }));
  assert.ok(comment.comment_id);

  const byIdentifier = await tester(App.searches.find_issue.operation.perform, bundle(ws, { identifier: 'ENG-1' }));
  assert.equal(byIdentifier.length, 1);
  const byTitle = await tester(App.searches.find_issue.operation.perform, bundle(ws, {
    title: 'crash on start (RENAMED)',
  }));
  assert.equal(byTitle[0].identifier, 'ENG-1');
  assert.deepEqual(
    await tester(App.searches.find_issue.operation.perform, bundle(ws, { title: 'crash on start' })),
    [],
    'an exact title is exact',
  );
  assert.deepEqual(
    await tester(App.searches.find_issue.operation.perform, bundle(ws, { identifier: 'ENG-99' })),
    [],
  );
  const text = await tester(App.searches.find_issue.operation.perform, bundle(ws, { query: 'Seen it', state: 'Done' }));
  assert.equal(text.length, 1);
  await assert.rejects(tester(App.searches.find_issue.operation.perform, bundle(ws, {})), /Give an identifier/);
});

test('a refused request says why', async () => {
  const ws = await kit.workspace();
  await assert.rejects(
    tester(App.creates.create_issue.operation.perform, bundle(ws, { team: 'NOPE', title: 'x' })),
    /team not found/,
  );
  await assert.rejects(
    tester(App.creates.update_issue.operation.perform, bundle(ws, { issue: 'ENG-404', title: 'x' })),
    /issue not found/,
  );
});

test('projects are created, updated and found', async () => {
  const ws = await kit.workspace();
  const made = await tester(App.creates.create_project.operation.perform, bundle(ws, {
    name: 'Launch',
    summary: 'First release',
    status: 'in_progress',
  }));
  assert.equal(made.status, 'in_progress');
  const updated = await tester(App.creates.update_project.operation.perform, bundle(ws, {
    project: made.project_id,
    status: 'completed',
    target_date: '2027-01-31T00:00:00.000Z',
  }));
  assert.equal(updated.status, 'completed');
  assert.equal(updated.target_date, '2027-01-31');
  const found = await tester(App.searches.find_project.operation.perform, bundle(ws, { name: 'launch' }));
  assert.equal(found.length, 1);
  assert.deepEqual(await tester(App.searches.find_project.operation.perform, bundle(ws, { name: 'Lau' })), []);
});

test('the dropdowns list teams, statuses by name, people, labels and projects', async () => {
  const ws = await kit.workspace();
  await kit.ok('POST', '/api/v1/labels/new', { token: ws.key, body: { name: 'Bug' } });
  await kit.ok('POST', '/api/v1/projects', { token: ws.key, body: { name: 'Launch' } });
  const teams = await tester(App.triggers.team_list.operation.perform, bundle(ws));
  assert.equal(teams[0].name, 'Eng (ENG)');
  const states = (await tester(App.triggers.state_list.operation.perform, bundle(ws))).map((s) => s.name);
  assert.ok(states.includes('Done') && states.includes('In Progress'), states.join());
  assert.equal(new Set(states).size, states.length);
  assert.ok((await tester(App.triggers.member_list.operation.perform, bundle(ws))).length >= 1);
  assert.equal((await tester(App.triggers.label_list.operation.perform, bundle(ws)))[0].name, 'Bug');
  assert.equal((await tester(App.triggers.project_list.operation.perform, bundle(ws)))[0].name, 'Launch');
});
