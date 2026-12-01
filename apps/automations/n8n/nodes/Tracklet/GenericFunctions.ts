import type {
	IDataObject,
	IExecuteFunctions,
	IHookFunctions,
	IHttpRequestMethods,
	IHttpRequestOptions,
	ILoadOptionsFunctions,
	INodePropertyOptions,
	IWebhookFunctions,
	JsonObject,
} from 'n8n-workflow';
import { NodeApiError } from 'n8n-workflow';

type Context = IExecuteFunctions | IHookFunctions | ILoadOptionsFunctions | IWebhookFunctions;

/** The object without what was left empty: a blank field means "not given". */
export function clean(values: IDataObject = {}): IDataObject {
	const out: IDataObject = {};
	for (const [key, value] of Object.entries(values)) {
		const empty =
			value === undefined ||
			value === null ||
			value === '' ||
			(Array.isArray(value) && value.length === 0);
		if (!empty) out[key] = value;
	}
	return out;
}

/** Calls the public API (`/api/v1`) of the server in the credentials, with the key. */
export async function trackletRequest(
	this: Context,
	method: IHttpRequestMethods,
	path: string,
	qs: IDataObject = {},
	body?: IDataObject,
	ignore: number[] = [],
): Promise<IDataObject> {
	const credentials = await this.getCredentials('trackletApi');
	const server = String(credentials.serverUrl).replace(/\/+$/, '');
	const options: IHttpRequestOptions = {
		method,
		url: `${server}/api/v1${path}`,
		qs: clean(qs),
		json: true,
		ignoreHttpStatusErrors: ignore.length > 0,
		returnFullResponse: ignore.length > 0,
	};
	if (body !== undefined) options.body = clean(body);
	let answer: unknown;
	try {
		answer = await this.helpers.httpRequestWithAuthentication.call(this, 'trackletApi', options);
	} catch (error) {
		const body = (error as { response?: { body?: { error?: string } } }).response?.body;
		throw new NodeApiError(this.getNode(), error as JsonObject, {
			message: body?.error ?? (error as Error).message,
		});
	}
	if (ignore.length === 0) return answer as IDataObject;
	// With statuses to answer for itself, the call returns the status too.
	const full = answer as { statusCode: number; body: IDataObject };
	if (ignore.includes(full.statusCode)) return {};
	if (full.statusCode >= 400) {
		throw new NodeApiError(this.getNode(), full.body as JsonObject, {
			httpCode: String(full.statusCode),
			message: String(full.body?.error ?? `Tracklet answered ${full.statusCode}`),
		});
	}
	return full.body;
}

const byName = (a: INodePropertyOptions, b: INodePropertyOptions) =>
	String(a.name).localeCompare(String(b.name));

/** The choices of a dropdown, from what the API lists. */
export async function choices(
	this: ILoadOptionsFunctions,
	what: 'teams' | 'states' | 'members' | 'labels' | 'projects',
): Promise<INodePropertyOptions[]> {
	switch (what) {
		case 'teams': {
			const { teams } = (await trackletRequest.call(this, 'GET', '/teams')) as {
				teams: Array<{ id: string; key: string; name: string }>;
			};
			return teams.map((t) => ({ name: `${t.name} (${t.key})`, value: t.id })).sort(byName);
		}
		case 'states': {
			// The name is the value: the API reads it in the issue's own team, so a status of
			// another team can never be picked by mistake.
			const { teams } = (await trackletRequest.call(this, 'GET', '/teams')) as {
				teams: Array<{ states: Array<{ name: string; position: string }> }>;
			};
			const seen = new Map<string, string>();
			for (const team of teams) {
				const ordered = [...team.states].sort((a, b) => (a.position < b.position ? -1 : 1));
				for (const s of ordered)
					if (!seen.has(s.name.toLowerCase())) seen.set(s.name.toLowerCase(), s.name);
			}
			return [...seen.values()].map((name) => ({ name, value: name }));
		}
		case 'members': {
			const { members } = (await trackletRequest.call(this, 'GET', '/members')) as {
				members: Array<{ id: string; name: string; is_agent: boolean }>;
			};
			return members
				.map((m) => ({ name: m.is_agent ? `${m.name} (agent)` : m.name, value: m.id }))
				.sort(byName);
		}
		case 'labels': {
			const { labels } = (await trackletRequest.call(this, 'GET', '/labels')) as {
				labels: Array<{ id: string; name: string }>;
			};
			return labels.map((l) => ({ name: l.name, value: l.id })).sort(byName);
		}
		default: {
			const { projects } = (await trackletRequest.call(this, 'GET', '/projects')) as {
				projects: Array<{ id: string; name: string }>;
			};
			return projects.map((p) => ({ name: p.name, value: p.id })).sort(byName);
		}
	}
}

/**
 * A delivery, or an item of a polling list, as one flat object: `id` tells one change from
 * another and `<kind>_id` is the issue's, comment's or project's own id. The nested state of an
 * issue is also given as `state_name` and `state_id`.
 */
export function flatten(delivery: IDataObject): IDataObject {
	const data = (delivery.data ?? {}) as IDataObject;
	const out: IDataObject = {
		...data,
		id: delivery.id,
		[`${String(delivery.event)}_id`]: data.id,
		action: delivery.action,
		changed: (delivery.changed ?? []) as string[],
		changed_by: (delivery.actor_id ?? null) as string | null,
		changed_at: delivery.created_at,
	};
	const state = data.state as IDataObject | undefined;
	if (state && typeof state === 'object') {
		out.state_name = state.name;
		out.state_id = state.id;
	}
	return out;
}

/** `YYYY-MM-DD` of a date n8n gives in any of its formats; empty stays empty. */
export function day(value: unknown): string | undefined {
	if (!value) return undefined;
	const text = String(value).trim();
	if (/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
	const parsed = new Date(text);
	return Number.isNaN(parsed.getTime()) ? text : parsed.toISOString().slice(0, 10);
}

export const PRIORITIES = [
	{ name: 'No Priority', value: 0 },
	{ name: 'Urgent', value: 1 },
	{ name: 'High', value: 2 },
	{ name: 'Medium', value: 3 },
	{ name: 'Low', value: 4 },
];

export const PROJECT_STATUSES = [
	{ name: 'Backlog', value: 'backlog' },
	{ name: 'Planned', value: 'planned' },
	{ name: 'In Progress', value: 'in_progress' },
	{ name: 'Completed', value: 'completed' },
	{ name: 'Canceled', value: 'canceled' },
];
