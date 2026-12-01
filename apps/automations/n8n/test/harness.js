// A stand-in for the parts of n8n that the nodes use, over a real Tracklet server: it makes the
// requests the way n8n's credential would (the key as a bearer token) and fails the way n8n does
// for an answer that is not a success.
const kit = require('../../testkit');

function api(options, key) {
	const url = new URL(options.url);
	for (const [k, v] of Object.entries(options.qs || {})) url.searchParams.set(k, String(v));
	return fetch(url, {
		method: options.method || 'GET',
		headers: {
			authorization: `Bearer ${key}`,
			...(options.body !== undefined ? { 'content-type': 'application/json' } : {}),
		},
		body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
	});
}

/** `this` for an operation or a hook of a node. */
function context({
	ws,
	params = {},
	items = [{ json: {} }],
	staticData = {},
	webhookUrl,
	continueOnFail = false,
	request,
	response,
}) {
	const node = {
		name: 'Tracklet',
		type: 'n8n-nodes-tracklet.tracklet',
		typeVersion: 1,
		parameters: {},
	};
	const self = {
		getInputData: () => items,
		getNode: () => node,
		getNodeParameter: (name, index, fallback) => {
			const value = Array.isArray(params) ? params[index]?.[name] : params[name];
			if (value === undefined) {
				if (fallback === undefined) throw new Error(`parameter ${name} is not set`);
				return fallback;
			}
			return value;
		},
		getCredentials: async () => ({ serverUrl: `${kit.url()}/`, apiKey: ws.key }),
		continueOnFail: () => continueOnFail,
		getWorkflowStaticData: () => staticData,
		getNodeWebhookUrl: () => webhookUrl,
		getRequestObject: () => request,
		getResponseObject: () => response,
		getBodyData: () => request.body,
		helpers: {
			returnJsonArray: (list) => [].concat(list).map((json) => ({ json })),
			httpRequestWithAuthentication: async (_name, options) => {
				const answer = await api(options, ws.key);
				const text = await answer.text();
				const body = text ? JSON.parse(text) : {};
				if (options.returnFullResponse) return { statusCode: answer.status, body };
				if (!answer.ok) {
					const error = new Error(`Request failed with status code ${answer.status}`);
					error.response = { status: answer.status, body };
					throw error;
				}
				return body;
			},
		},
	};
	return self;
}

module.exports = { context, kit };
