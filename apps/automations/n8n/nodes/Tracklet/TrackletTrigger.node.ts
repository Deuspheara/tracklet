import { createHmac, timingSafeEqual } from 'crypto';
import type {
	IDataObject,
	IHookFunctions,
	ILoadOptionsFunctions,
	INodePropertyOptions,
	INodeType,
	INodeTypeDescription,
	IWebhookFunctions,
	IWebhookResponseData,
} from 'n8n-workflow';
import { NodeConnectionTypes } from 'n8n-workflow';
import { choices, flatten, PROJECT_STATUSES, trackletRequest } from './GenericFunctions';

/** What a choice of events asks of the server: the kinds and the actions, and the exact pairs. */
function wanted(events: string[]): { kinds: string[]; actions: string[] } {
	const kinds = new Set<string>();
	const actions = new Set<string>();
	for (const e of events) {
		const [kind, action] = e.split('.');
		kinds.add(kind);
		actions.add(action);
	}
	return { kinds: [...kinds], actions: [...actions] };
}

function signed(secret: string, raw: Buffer | string): string {
	return `sha256=${createHmac('sha256', secret).update(raw).digest('hex')}`;
}

export class TrackletTrigger implements INodeType {
	description: INodeTypeDescription = {
		displayName: 'Tracklet Trigger',
		name: 'trackletTrigger',
		icon: { light: 'file:tracklet.svg', dark: 'file:tracklet.dark.svg' },
		group: ['trigger'],
		version: [1],
		subtitle: '={{$parameter["events"].join(", ")}}',
		description:
			'Starts a workflow when issues, comments or projects in Tracklet are made or changed',
		defaults: { name: 'Tracklet Trigger' },
		inputs: [],
		outputs: [NodeConnectionTypes.Main],
		credentials: [{ name: 'trackletApi', required: true }],
		webhooks: [
			{
				name: 'default',
				httpMethod: 'POST',
				responseMode: 'onReceived',
				path: 'webhook',
			},
		],
		properties: [
			{
				displayName: 'Events',
				name: 'events',
				type: 'multiOptions',
				required: true,
				default: ['issue.create'],
				options: [
					{ name: 'Comment Added', value: 'comment.create' },
					{ name: 'Issue Created', value: 'issue.create' },
					{ name: 'Issue Updated', value: 'issue.update' },
					{ name: 'Project Created', value: 'project.create' },
					{ name: 'Project Updated', value: 'project.update' },
				],
				description:
					'What starts the workflow. The key must be allowed to subscribe (Settings → API tokens → “Key for an automation tool”).',
			},
			{
				displayName: 'Filters',
				name: 'filters',
				type: 'collection',
				placeholder: 'Add Filter',
				default: {},
				options: [
					{
						displayName: 'Only When the Status Changes',
						name: 'statusChanged',
						type: 'boolean',
						default: false,
						description: 'Whether to skip updates of the title, the description and the like',
					},
					{
						displayName: 'Project Status',
						name: 'projectStatus',
						type: 'options',
						options: PROJECT_STATUSES,
						default: 'completed',
						description: 'Only projects with this status (after the change)',
					},
					{
						displayName: 'Status Name or ID',
						name: 'state',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getStates' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
						hint: 'Only issues, and comments on issues, in this status',
					},
					{
						displayName: 'Team Name or ID',
						name: 'team',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getTeams' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
						hint: 'Only issues, and comments on issues, of this team',
					},
				],
			},
		],
	};

	methods = {
		loadOptions: {
			async getTeams(this: ILoadOptionsFunctions): Promise<INodePropertyOptions[]> {
				return await choices.call(this, 'teams');
			},
			async getStates(this: ILoadOptionsFunctions): Promise<INodePropertyOptions[]> {
				return await choices.call(this, 'states');
			},
		},
	};

	webhookMethods = {
		default: {
			// The subscription of this workflow is the one whose id was kept, if the server has it.
			async checkExists(this: IHookFunctions): Promise<boolean> {
				const data = this.getWorkflowStaticData('node');
				if (!data.webhookId) return false;
				const { webhooks } = (await trackletRequest.call(this, 'GET', '/webhooks')) as {
					webhooks: Array<{ id: string; url: string }>;
				};
				const url = this.getNodeWebhookUrl('default');
				const found = webhooks.find((w) => w.id === data.webhookId && w.url === url);
				if (!found) {
					delete data.webhookId;
					delete data.secret;
				}
				return Boolean(found);
			},

			async create(this: IHookFunctions): Promise<boolean> {
				const events = this.getNodeParameter('events') as string[];
				const filters = this.getNodeParameter('filters', {}) as IDataObject;
				const { kinds, actions } = wanted(events);
				const hasItems = kinds.includes('issue') || kinds.includes('comment');
				const made = await trackletRequest.call(
					this,
					'POST',
					'/webhooks',
					{},
					{
						url: this.getNodeWebhookUrl('default') as string,
						events: kinds,
						actions,
						team: hasItems ? (filters.team as string) : undefined,
						state: hasItems && filters.state ? [filters.state as string] : [],
						status:
							kinds.includes('project') && filters.projectStatus
								? [filters.projectStatus as string]
								: [],
						changed: filters.statusChanged && events.includes('issue.update') ? ['state_id'] : [],
					},
				);
				const data = this.getWorkflowStaticData('node');
				data.webhookId = made.id as string;
				data.secret = made.secret as string;
				return true;
			},

			async delete(this: IHookFunctions): Promise<boolean> {
				const data = this.getWorkflowStaticData('node');
				if (data.webhookId) {
					// Already gone is what was asked for.
					await trackletRequest.call(
						this,
						'DELETE',
						`/webhooks/${encodeURIComponent(String(data.webhookId))}`,
						{},
						undefined,
						[404],
					);
				}
				delete data.webhookId;
				delete data.secret;
				return true;
			},
		},
	};

	async webhook(this: IWebhookFunctions): Promise<IWebhookResponseData> {
		const req = this.getRequestObject();
		const res = this.getResponseObject();
		const data = this.getWorkflowStaticData('node');
		const secret = data.secret as string | undefined;
		const raw = (req as { rawBody?: Buffer | string }).rawBody;
		const given = req.header('tracklet-signature') ?? '';
		// Only Tracklet knows the secret: anything else is refused, and so is a delivery that
		// cannot be checked.
		const expected = secret && raw ? signed(secret, raw) : undefined;
		const same =
			expected !== undefined &&
			given.length === expected.length &&
			timingSafeEqual(Buffer.from(given), Buffer.from(expected));
		if (!same) {
			res.status(401).send('Unauthorized').end();
			return { noWebhookResponse: true };
		}

		const delivery = this.getBodyData() as IDataObject;
		const events = this.getNodeParameter('events') as string[];
		// The server sends every action of every kind asked for; only the pairs chosen start a run.
		if (!events.includes(`${String(delivery.event)}.${String(delivery.action)}`)) {
			return { webhookResponse: 'ignored' };
		}
		return { workflowData: [this.helpers.returnJsonArray([flatten(delivery)])] };
	}
}
