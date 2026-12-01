const test = require('node:test');
const assert = require('node:assert/strict');
const { App, tester, bundle, kit } = require('./support');

const subscribe = (trigger, ws, target, input) =>
  tester(App.triggers[trigger].operation.performSubscribe, bundle(ws, input, { targetUrl: target.url }));

/** What the hook of `trigger` hears, as the Zap would get it. */
const perform = (trigger, ws, delivery, subscribeData) =>
  tester(App.triggers[trigger].operation.perform, bundle(ws, {}, { cleanedRequest: delivery, subscribeData }));

test('a new-issue hook is subscribed, hears a person, gets flat items and is removed', async () => {
  const ws = await kit.workspace();
  const target = await kit.receiver();
  try {
    const hook = await subscribe('new_issue', ws, target, { team: ws.team });
    assert.ok(hook.id && hook.secret.startsWith('tlwh_'));
    assert.deepEqual(hook.actions, ['create']);

    await kit.asPerson(ws, 'POST', '/api/v1/issues', { team: 'ENG', title: 'From a person', workspace: ws.id });
    // What its own key makes is not told to it: a Zap does not loop.
    await kit.ok('POST', '/api/v1/issues', { token: ws.key, body: { team: 'ENG', title: 'From the key' } });
    const first = await kit.until(() => target.got[0], { what: 'the delivery' });
    assert.equal(first.headers['tracklet-signature'], kit.signature(hook.secret, first.raw));
    const [item] = await perform('new_issue', ws, first.json, hook);
    assert.equal(item.title, 'From a person');
    assert.equal(item.issue_id, first.json.data.id);
    assert.equal(item.id, first.json.id);
    assert.equal(item.state_name, 'Todo');
    assert.equal(item.action, 'create');
    await new Promise((r) => setTimeout(r, 6000));
    assert.equal(target.got.length, 1, 'nothing for what its own key made');

    // The polling list Zapier shows as samples is the same item.
    const sample = await tester(App.triggers.new_issue.operation.performList, bundle(ws, {}));
    assert.ok(sample.some((s) => s.title === 'From the key'));
    assert.deepEqual(Object.keys(sample[0]).sort(), Object.keys(item).sort().filter((k) => k !== 'changed_by' || k in sample[0]));

    await tester(App.triggers.new_issue.operation.performUnsubscribe, bundle(ws, {}, { subscribeData: hook }));
    assert.deepEqual((await kit.ok('GET', '/api/v1/webhooks', { token: ws.key })).webhooks, []);
    // Removing it twice is not an error.
    await tester(App.triggers.new_issue.operation.performUnsubscribe, bundle(ws, {}, { subscribeData: hook }));
  } finally {
    await target.close();
  }
});

test('an updated-issue hook with a status and "only when the status changes"', async () => {
  const ws = await kit.workspace();
  const target = await kit.receiver();
  try {
    const hook = await subscribe('updated_issue', ws, target, { state: 'Done', status_changed: true });
    assert.deepEqual(hook.changed, ['state_id']);
    await kit.asPerson(ws, 'POST', '/api/v1/issues', { team: 'ENG', title: 'One', workspace: ws.id });
    await kit.tick();
    await kit.asPerson(ws, 'PATCH', '/api/v1/issues/ENG-1', { title: 'One!', workspace: ws.id });
    await kit.tick();
    await kit.asPerson(ws, 'PATCH', '/api/v1/issues/ENG-1', { state: 'Done', workspace: ws.id });
    const got = await kit.until(() => target.got[0], { what: 'the move to Done' });
    const [item] = await perform('updated_issue', ws, got.json, hook);
    assert.equal(item.action, 'update');
    assert.equal(item.state_name, 'Done');
    assert.ok(item.changed.includes('state_id'));
    assert.equal(target.got.length, 1);
    const samples = await tester(App.triggers.updated_issue.operation.performList, bundle(ws, { state: 'Done', status_changed: true }));
    assert.equal(samples.length, 1);
    assert.notEqual(samples[0].id, undefined);
  } finally {
    await target.close();
  }
});

test('comment and project hooks, and a filter the server refuses is said', async () => {
  const ws = await kit.workspace();
  const target = await kit.receiver();
  try {
    const comments = await subscribe('new_comment', ws, target, {});
    const projects = await subscribe('updated_project', ws, target, { status: 'completed' });
    await kit.asPerson(ws, 'POST', '/api/v1/issues', { team: 'ENG', title: 'One', workspace: ws.id });
    await kit.asPerson(ws, 'POST', '/api/v1/issues/ENG-1/comments', { body: 'Hello', workspace: ws.id });
    const made = await kit.asPerson(ws, 'POST', '/api/v1/projects', { name: 'Launch', workspace: ws.id });
    await kit.tick();
    await kit.asPerson(ws, 'PATCH', `/api/v1/projects/${made.id}`, { status: 'in_progress', workspace: ws.id });
    await kit.tick();
    await kit.asPerson(ws, 'PATCH', `/api/v1/projects/${made.id}`, { status: 'completed', workspace: ws.id });
    await kit.until(() => target.got.length >= 2, { what: 'two deliveries' });
    const kinds = target.got.map((g) => `${g.json.event}:${g.json.action}`).sort();
    assert.deepEqual(kinds, ['comment:create', 'project:update']);
    const comment = target.got.find((g) => g.json.event === 'comment').json;
    const [c] = await perform('new_comment', ws, comment, comments);
    assert.equal(c.body, 'Hello');
    assert.equal(c.issue, 'ENG-1');
    const project = target.got.find((g) => g.json.event === 'project').json;
    const [p] = await perform('updated_project', ws, project, projects);
    assert.equal(p.status, 'completed');
    assert.equal(p.project_id, made.id);

    await assert.rejects(subscribe('new_project', ws, target, { status: 'soon' }), /unknown project status/);
  } finally {
    await target.close();
  }
});

test('a delivery that is not a Tracklet event gives nothing', async () => {
  const ws = await kit.workspace();
  assert.deepEqual(await perform('new_issue', ws, { hello: 'world' }, {}), []);
  assert.deepEqual(await perform('new_issue', ws, null, {}), []);
});
