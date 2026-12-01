const test = require('node:test');
const assert = require('node:assert/strict');
const { Tracklet } = require('../dist/nodes/Tracklet/Tracklet.node');
const { TrackletApi } = require('../dist/credentials/TrackletApi.credentials');
const { context, kit } = require('./harness');

const node = new Tracklet();

/** One run of the node on one item, with its parameters. */
async function run(ws, params, opts = {}) {
	const [out] = await node.execute.call(context({ ws, params: [params], ...opts }));
	return out.map((o) => o.json);
}

test('the credential signs requests with the key and tests itself on /me', () => {
	const credential = new TrackletApi();
	assert.equal(credential.name, 'trackletApi');
	assert.equal(
		credential.authenticate.properties.headers.Authorization,
		'=Bearer {{$credentials.apiKey}}',
	);
	assert.equal(credential.test.request.url, '/api/v1/me');
	const url = credential.properties.find((p) => p.name === 'serverUrl');
	assert.equal(url.default, 'https://tracklet.tavren.app');
	assert.equal(credential.properties.find((p) => p.name === 'apiKey').typeOptions.password, true);
});

test('the node offers every action of the plan', () => {
	const props = node.description.properties;
	const ops = (resource) =>
		props
			.filter((p) => p.name === 'operation' && p.displayOptions.show.resource.includes(resource))
			.flatMap((p) => p.options.map((o) => o.value))
			.sort();
	assert.deepEqual(ops('issue'), [
		'changeStatus',
		'create',
		'findOrCreate',
		'get',
		'getAll',
		'update',
	]);
	assert.deepEqual(ops('comment'), ['create']);
	assert.deepEqual(ops('project'), ['create', 'getAll', 'update']);
});

test('issues are created, updated, moved, read and listed', async () => {
	const ws = await kit.workspace();
	const [made] = await run(ws, {
		resource: 'issue',
		operation: 'create',
		team: 'ENG',
		title: 'Crash on start',
		additionalFields: {
			description: 'It **crashes**.',
			priority: 2,
			due_date: '2026-12-24T09:00:00.000Z',
		},
	});
	assert.equal(made.identifier, 'ENG-1');
	assert.equal(made.issue_id, made.id);
	assert.equal(made.due_date, '2026-12-24');
	assert.equal(made.state_name, 'Todo');
	assert.equal(made.comments, undefined);

	const [renamed] = await run(ws, {
		resource: 'issue',
		operation: 'update',
		issue: 'ENG-1',
		updateFields: { title: 'Crash on start!', state: '' },
	});
	assert.equal(renamed.title, 'Crash on start!');
	assert.equal(renamed.priority, 2, 'what is left empty stays');

	const [moved] = await run(ws, {
		resource: 'issue',
		operation: 'changeStatus',
		issue: 'ENG-1',
		status: 'Done',
	});
	assert.equal(moved.state_name, 'Done');
	const [read] = await run(ws, { resource: 'issue', operation: 'get', issue: 'ENG-1' });
	assert.equal(read.state_name, 'Done');

	await run(ws, {
		resource: 'issue',
		operation: 'create',
		team: 'ENG',
		title: 'Second',
		additionalFields: {},
	});
	const all = await run(ws, { resource: 'issue', operation: 'getAll', limit: 10, filters: {} });
	assert.deepEqual(
		all.map((i) => i.identifier),
		['ENG-2', 'ENG-1'],
	);
	const done = await run(ws, {
		resource: 'issue',
		operation: 'getAll',
		limit: 10,
		filters: { state: 'Done', open: false },
	});
	assert.deepEqual(
		done.map((i) => i.identifier),
		['ENG-1'],
	);
	const open = await run(ws, {
		resource: 'issue',
		operation: 'getAll',
		limit: 10,
		filters: { open: true },
	});
	assert.deepEqual(
		open.map((i) => i.identifier),
		['ENG-2'],
	);
});

test('find or create finds by exact title and creates only when there is none', async () => {
	const ws = await kit.workspace();
	const params = {
		resource: 'issue',
		operation: 'findOrCreate',
		team: 'ENG',
		title: 'Weekly report',
		additionalFields: {},
	};
	const [first] = await run(ws, params);
	assert.equal(first.created, true);
	const [again] = await run(ws, { ...params, title: 'weekly REPORT' });
	assert.equal(again.created, false);
	assert.equal(again.identifier, first.identifier);
	const [other] = await run(ws, { ...params, title: 'Weekly' });
	assert.equal(other.created, true, 'a title that only starts alike is another issue');
});

test('comments and projects', async () => {
	const ws = await kit.workspace();
	await run(ws, {
		resource: 'issue',
		operation: 'create',
		team: 'ENG',
		title: 'One',
		additionalFields: {},
	});
	const [comment] = await run(ws, {
		resource: 'comment',
		operation: 'create',
		issue: 'ENG-1',
		body: 'Seen it.',
	});
	assert.equal(comment.issue, 'ENG-1');
	const full = await kit.ok('GET', '/api/v1/issues/ENG-1', { token: ws.key });
	assert.equal(full.comments[0].body, 'Seen it.');

	const [project] = await run(ws, {
		resource: 'project',
		operation: 'create',
		name: 'Launch',
		projectFields: { status: 'in_progress', summary: 'First release' },
	});
	assert.equal(project.status, 'in_progress');
	const [updated] = await run(ws, {
		resource: 'project',
		operation: 'update',
		project: project.project_id,
		projectFields: { status: 'completed', target_date: '2027-01-31T00:00:00Z' },
	});
	assert.equal(updated.status, 'completed');
	assert.equal(updated.target_date, '2027-01-31');
	const named = await run(ws, { resource: 'project', operation: 'getAll', exactName: 'launch' });
	assert.equal(named.length, 1);
	assert.equal(
		(await run(ws, { resource: 'project', operation: 'getAll', exactName: 'lau' })).length,
		0,
	);
});

test('a refused request says why, and continue on fail keeps the run going', async () => {
	const ws = await kit.workspace();
	await assert.rejects(
		run(ws, { resource: 'issue', operation: 'get', issue: 'ENG-404' }),
		/issue not found/,
	);
	const kept = await run(
		ws,
		{ resource: 'issue', operation: 'create', team: 'NOPE', title: 'x', additionalFields: {} },
		{ continueOnFail: true },
	);
	assert.match(kept[0].error, /team not found/);
});

test('every item of a run is handled, with its own parameters', async () => {
	const ws = await kit.workspace();
	const items = [{ json: {} }, { json: {} }];
	const [out] = await node.execute.call(
		context({
			ws,
			items,
			params: [
				{ resource: 'issue', operation: 'create', team: 'ENG', title: 'A', additionalFields: {} },
				{ resource: 'issue', operation: 'create', team: 'ENG', title: 'B', additionalFields: {} },
			],
		}),
	);
	assert.deepEqual(
		out.map((o) => o.json.title),
		['A', 'B'],
	);
	assert.deepEqual(
		out.map((o) => o.pairedItem.item),
		[0, 1],
	);
});

test('the dropdowns list teams, statuses by name, people, labels and projects', async () => {
	const ws = await kit.workspace();
	await kit.ok('POST', '/api/v1/labels/new', { token: ws.key, body: { name: 'Bug' } });
	await kit.ok('POST', '/api/v1/projects', { token: ws.key, body: { name: 'Launch' } });
	const load = (name) => node.methods.loadOptions[name].call(context({ ws }));
	assert.equal((await load('getTeams'))[0].name, 'Eng (ENG)');
	const states = (await load('getStates')).map((s) => s.value);
	assert.ok(states.includes('Done') && states.includes('In Progress'));
	assert.equal(new Set(states).size, states.length);
	assert.ok((await load('getMembers')).length >= 1);
	assert.equal((await load('getLabels'))[0].name, 'Bug');
	assert.equal((await load('getProjects'))[0].name, 'Launch');
});
