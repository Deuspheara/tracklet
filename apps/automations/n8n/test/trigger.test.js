const http = require('node:http');
const test = require('node:test');
const assert = require('node:assert/strict');
const { TrackletTrigger } = require('../dist/nodes/Tracklet/TrackletTrigger.node');
const { context, kit } = require('./harness');

const trigger = new TrackletTrigger();

/**
 * A stand-in for n8n's webhook endpoint: what is posted is handed to the trigger the way n8n
 * does, with the raw body and the headers, and what the workflow would start with is kept.
 */
async function endpoint(ws, params, staticData) {
	const started = [];
	const refused = [];
	const server = http.createServer((req, res) => {
		const chunks = [];
		req.on('data', (c) => chunks.push(c));
		req.on('end', async () => {
			const raw = Buffer.concat(chunks);
			const answer = {
				status(code) {
					this.code = code;
					return this;
				},
				send() {
					return this;
				},
				end() {
					res.statusCode = this.code || 200;
					res.end();
				},
			};
			const request = {
				rawBody: raw,
				body: JSON.parse(raw.toString()),
				header: (n) => req.headers[n.toLowerCase()],
			};
			const out = await trigger.webhook.call(
				context({ ws, params, staticData, request, response: answer }),
			);
			if (out.workflowData) started.push(...out.workflowData[0].map((i) => i.json));
			else if (out.noWebhookResponse) refused.push(request.body);
			if (!out.noWebhookResponse) {
				res.statusCode = 200;
				res.end();
			}
		});
	});
	await new Promise((r) => server.listen(0, '127.0.0.1', r));
	return {
		url: `http://127.0.0.1:${server.address().port}/webhook/abc`,
		started,
		refused,
		post: (body, headers = {}) =>
			fetch(`http://127.0.0.1:${server.address().port}/webhook/abc`, {
				method: 'POST',
				headers: { 'content-type': 'application/json', ...headers },
				body: JSON.stringify(body),
			}),
		close: () => new Promise((r) => server.close(r)),
	};
}

test("activating subscribes, a person's change starts the workflow, deactivating removes it", async () => {
	const ws = await kit.workspace();
	const params = { events: ['issue.create', 'issue.update'], filters: { state: 'Done' } };
	const data = {};
	const hook = await endpoint(ws, params, data);
	try {
		const ctx = () => context({ ws, params, staticData: data, webhookUrl: hook.url });
		assert.equal(await trigger.webhookMethods.default.checkExists.call(ctx()), false);
		assert.equal(await trigger.webhookMethods.default.create.call(ctx()), true);
		assert.ok(data.webhookId && data.secret.startsWith('tlwh_'));
		assert.equal(await trigger.webhookMethods.default.checkExists.call(ctx()), true);

		const mine = (await kit.ok('GET', '/api/v1/webhooks', { token: ws.key })).webhooks;
		assert.deepEqual(mine[0].actions.sort(), ['create', 'update']);
		assert.deepEqual(mine[0].state, ['Done']);

		// The hook's address is the endpoint above, so the real server posts to it.
		await kit.asPerson(ws, 'POST', '/api/v1/issues', {
			team: 'ENG',
			title: 'Open one',
			workspace: ws.id,
		});
		await kit.tick();
		await kit.asPerson(ws, 'PATCH', '/api/v1/issues/ENG-1', { state: 'Done', workspace: ws.id });
		const item = await kit.until(() => hook.started[0], { what: 'the run' });
		assert.equal(item.title, 'Open one');
		assert.equal(item.state_name, 'Done');
		assert.equal(item.action, 'update');
		const issue = await kit.ok('GET', '/api/v1/issues/ENG-1', { token: ws.key });
		assert.equal(item.issue_id, issue.id);
		assert.ok(item.changed.includes('state_id'));
		assert.equal(hook.started.length, 1);

		assert.equal(await trigger.webhookMethods.default.delete.call(ctx()), true);
		assert.deepEqual((await kit.ok('GET', '/api/v1/webhooks', { token: ws.key })).webhooks, []);
		assert.equal(data.webhookId, undefined);
		// Deactivating twice is not an error.
		assert.equal(await trigger.webhookMethods.default.delete.call(ctx()), true);
		assert.equal(await trigger.webhookMethods.default.checkExists.call(ctx()), false);
	} finally {
		await hook.close();
	}
});

test('a delivery that is not signed by Tracklet is refused, and an event not chosen is ignored', async () => {
	const ws = await kit.workspace();
	const params = { events: ['comment.create'], filters: {} };
	const data = { webhookId: 'x', secret: 'tlwh_secret' };
	const hook = await endpoint(ws, params, data);
	try {
		const delivery = {
			id: 'd1',
			version: 1,
			event: 'comment',
			action: 'create',
			actor_id: null,
			created_at: 1,
			changed: [],
			data: { id: 'c1', issue_id: 'i1', issue: 'ENG-1', body: 'Hello' },
		};
		const raw = JSON.stringify(delivery);
		const forged = await hook.post(delivery, { 'tracklet-signature': kit.signature('wrong', raw) });
		assert.equal(forged.status, 401);
		const unsigned = await hook.post(delivery);
		assert.equal(unsigned.status, 401);
		assert.equal(hook.started.length, 0);

		const good = await hook.post(delivery, {
			'tracklet-signature': kit.signature('tlwh_secret', raw),
		});
		assert.equal(good.status, 200);
		assert.equal(hook.started.length, 1);
		assert.equal(hook.started[0].comment_id, 'c1');
		assert.equal(hook.started[0].body, 'Hello');

		// Signed, but not what was asked for: the server may send more kinds than were chosen.
		const other = {
			...delivery,
			id: 'd2',
			event: 'issue',
			action: 'update',
			data: { id: 'i1', title: 'x' },
		};
		const otherRaw = JSON.stringify(other);
		const ignored = await hook.post(other, {
			'tracklet-signature': kit.signature('tlwh_secret', otherRaw),
		});
		assert.equal(ignored.status, 200);
		assert.equal(hook.started.length, 1);
	} finally {
		await hook.close();
	}
});

test('the trigger refuses to run without a kept secret', async () => {
	const ws = await kit.workspace();
	const hook = await endpoint(ws, { events: ['issue.create'], filters: {} }, {});
	try {
		const body = { id: 'd', event: 'issue', action: 'create', data: { id: 'i' } };
		const answer = await hook.post(body, {
			'tracklet-signature': kit.signature('anything', JSON.stringify(body)),
		});
		assert.equal(answer.status, 401);
	} finally {
		await hook.close();
	}
});
