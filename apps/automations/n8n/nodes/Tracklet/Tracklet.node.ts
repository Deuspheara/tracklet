import type {
	IDataObject,
	IExecuteFunctions,
	ILoadOptionsFunctions,
	INodeExecutionData,
	INodePropertyOptions,
	INodeType,
	INodeTypeDescription,
} from 'n8n-workflow';
import { NodeConnectionTypes, NodeOperationError } from 'n8n-workflow';
import { choices, day, PRIORITIES, PROJECT_STATUSES, trackletRequest } from './GenericFunctions';

const issueFields = (verb: 'create' | 'update'): INodeTypeDescription['properties'][number] => ({
	displayName: verb === 'create' ? 'Additional Fields' : 'Update Fields',
	name: verb === 'create' ? 'additionalFields' : 'updateFields',
	type: 'collection',
	placeholder: 'Add Field',
	default: {},
	displayOptions: { show: { resource: ['issue'], operation: [verb] } },
	options: [
		...(verb === 'update'
			? [{ displayName: 'Title', name: 'title', type: 'string' as const, default: '' }]
			: []),
		{
			displayName: 'Assignee Name or ID',
			name: 'assignee_id',
			type: 'options',
			typeOptions: { loadOptionsMethod: 'getMembers' },
			default: '',
			description:
				'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
		},
		{
			displayName: 'Description',
			name: 'description',
			type: 'string',
			typeOptions: { rows: 4 },
			default: '',
			description: 'Markdown. Replaces the description of an issue that is updated.',
		},
		{
			displayName: 'Due Date',
			name: 'due_date',
			type: 'dateTime',
			default: '',
			description: 'Only the day counts',
		},
		{
			displayName: 'Label Names or IDs',
			name: 'labels',
			type: 'multiOptions',
			typeOptions: { loadOptionsMethod: 'getLabels' },
			default: [],
			description:
				'Choose from the list, or specify IDs using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
			hint: 'Replaces the labels of an issue that is updated',
		},
		{
			displayName: 'Priority',
			name: 'priority',
			type: 'options',
			options: PRIORITIES,
			default: 0,
		},
		{
			displayName: 'Project Name or ID',
			name: 'project',
			type: 'options',
			typeOptions: { loadOptionsMethod: 'getProjects' },
			default: '',
			description:
				'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
			hint: 'Use “none” to take an issue out of its project',
		},
		{
			displayName: 'Status Name or ID',
			name: 'state',
			type: 'options',
			typeOptions: { loadOptionsMethod: 'getStates' },
			default: '',
			description:
				'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
			hint: 'Empty: a new issue gets the first “to do” status of its team',
		},
	],
});

const team = (operations: string[], required = true) => ({
	displayName: 'Team Name or ID',
	name: 'team',
	type: 'options' as const,
	typeOptions: { loadOptionsMethod: 'getTeams' },
	required,
	default: '',
	description:
		'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
	displayOptions: { show: { resource: ['issue'], operation: operations } },
});

const issueId = (operations: string[]) => ({
	displayName: 'Issue',
	name: 'issue',
	type: 'string' as const,
	required: true,
	default: '',
	placeholder: 'ENG-12',
	description: 'The identifier of the issue, such as ENG-12, or its ID',
	displayOptions: { show: { resource: ['issue', 'comment'], operation: operations } },
});

export class Tracklet implements INodeType {
	description: INodeTypeDescription = {
		displayName: 'Tracklet',
		name: 'tracklet',
		icon: { light: 'file:tracklet.svg', dark: 'file:tracklet.dark.svg' },
		group: ['input'],
		version: [1],
		subtitle: '={{$parameter["operation"] + ": " + $parameter["resource"]}}',
		description: 'Create, update and find issues, comments and projects in Tracklet',
		defaults: { name: 'Tracklet' },
		usableAsTool: true,
		inputs: [NodeConnectionTypes.Main],
		outputs: [NodeConnectionTypes.Main],
		credentials: [{ name: 'trackletApi', required: true }],
		properties: [
			{
				displayName: 'Resource',
				name: 'resource',
				type: 'options',
				noDataExpression: true,
				options: [
					{ name: 'Comment', value: 'comment' },
					{ name: 'Issue', value: 'issue' },
					{ name: 'Project', value: 'project' },
				],
				default: 'issue',
			},

			// Issue
			{
				displayName: 'Operation',
				name: 'operation',
				type: 'options',
				noDataExpression: true,
				displayOptions: { show: { resource: ['issue'] } },
				options: [
					{
						name: 'Change Status',
						value: 'changeStatus',
						action: 'Change the status of an issue',
					},
					{ name: 'Create', value: 'create', action: 'Create an issue' },
					{
						name: 'Find or Create',
						value: 'findOrCreate',
						description: 'Find an issue by its exact title, or create it when there is none',
						action: 'Find or create an issue',
					},
					{ name: 'Get', value: 'get', action: 'Get an issue' },
					{ name: 'Get Many', value: 'getAll', action: 'Get many issues' },
					{ name: 'Update', value: 'update', action: 'Update an issue' },
				],
				default: 'create',
			},
			team(['create', 'findOrCreate']),
			{
				displayName: 'Title',
				name: 'title',
				type: 'string',
				required: true,
				default: '',
				displayOptions: { show: { resource: ['issue'], operation: ['create', 'findOrCreate'] } },
				description: 'For Find or Create: the whole title, ignoring capitals',
			},
			issueId(['get', 'update', 'changeStatus']),
			{
				displayName: 'Status Name or ID',
				name: 'status',
				type: 'options',
				typeOptions: { loadOptionsMethod: 'getStates' },
				required: true,
				default: '',
				displayOptions: { show: { resource: ['issue'], operation: ['changeStatus'] } },
				description:
					'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
			},
			issueFields('create'),
			issueFields('update'),
			{
				displayName: 'Limit',
				name: 'limit',
				type: 'number',
				typeOptions: { minValue: 1, maxValue: 200 },
				default: 50,
				displayOptions: { show: { resource: ['issue'], operation: ['getAll'] } },
				description: 'Max number of results to return',
			},
			{
				displayName: 'Filters',
				name: 'filters',
				type: 'collection',
				placeholder: 'Add Filter',
				default: {},
				displayOptions: { show: { resource: ['issue'], operation: ['getAll'] } },
				options: [
					{
						displayName: 'Exact Title',
						name: 'title',
						type: 'string',
						default: '',
						description: 'The whole title, ignoring capitals',
					},
					{
						displayName: 'Open Only',
						name: 'open',
						type: 'boolean',
						default: false,
						description: 'Whether to leave out done and canceled issues',
					},
					{
						displayName: 'Status Name or ID',
						name: 'state',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getStates' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
					},
					{
						displayName: 'Team Name or ID',
						name: 'team',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getTeams' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
					},
					{
						displayName: 'Text',
						name: 'q',
						type: 'string',
						default: '',
						description: 'In the title, the description or a comment',
					},
				],
			},

			// Comment
			{
				displayName: 'Operation',
				name: 'operation',
				type: 'options',
				noDataExpression: true,
				displayOptions: { show: { resource: ['comment'] } },
				options: [{ name: 'Create', value: 'create', action: 'Add a comment to an issue' }],
				default: 'create',
			},
			issueId(['create']),
			{
				displayName: 'Comment',
				name: 'body',
				type: 'string',
				typeOptions: { rows: 4 },
				required: true,
				default: '',
				displayOptions: { show: { resource: ['comment'], operation: ['create'] } },
				description: 'Markdown',
			},

			// Project
			{
				displayName: 'Operation',
				name: 'operation',
				type: 'options',
				noDataExpression: true,
				displayOptions: { show: { resource: ['project'] } },
				options: [
					{ name: 'Create', value: 'create', action: 'Create a project' },
					{ name: 'Get Many', value: 'getAll', action: 'Get many projects' },
					{ name: 'Update', value: 'update', action: 'Update a project' },
				],
				default: 'create',
			},
			{
				displayName: 'Name',
				name: 'name',
				type: 'string',
				required: true,
				default: '',
				displayOptions: { show: { resource: ['project'], operation: ['create'] } },
			},
			{
				displayName: 'Project Name or ID',
				name: 'project',
				type: 'options',
				typeOptions: { loadOptionsMethod: 'getProjects' },
				required: true,
				default: '',
				displayOptions: { show: { resource: ['project'], operation: ['update'] } },
				description:
					'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
			},
			{
				displayName: 'Additional Fields',
				name: 'projectFields',
				type: 'collection',
				placeholder: 'Add Field',
				default: {},
				displayOptions: { show: { resource: ['project'], operation: ['create', 'update'] } },
				options: [
					{
						displayName: 'Lead Name or ID',
						name: 'lead_id',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getMembers' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
						hint: 'Only when updating',
					},
					{
						displayName: 'Name',
						name: 'name',
						type: 'string',
						default: '',
						description: 'The new name. Only when updating.',
					},
					{
						displayName: 'Start Date',
						name: 'start_date',
						type: 'dateTime',
						default: '',
						description: 'Only when updating',
					},
					{
						displayName: 'Status',
						name: 'status',
						type: 'options',
						options: PROJECT_STATUSES,
						default: 'planned',
					},
					{ displayName: 'Summary', name: 'summary', type: 'string', default: '' },
					{
						displayName: 'Target Date',
						name: 'target_date',
						type: 'dateTime',
						default: '',
						description: 'Only when updating',
					},
					{
						displayName: 'Team Name or ID',
						name: 'team',
						type: 'options',
						typeOptions: { loadOptionsMethod: 'getTeams' },
						default: '',
						description:
							'Choose from the list, or specify an ID using an <a href="https://docs.n8n.io/code/expressions/">expression</a>',
						hint: 'Only when creating',
					},
				],
			},
			{
				displayName: 'Exact Name',
				name: 'exactName',
				type: 'string',
				default: '',
				displayOptions: { show: { resource: ['project'], operation: ['getAll'] } },
				description:
					'Only the project with this whole name, ignoring capitals. Leave empty for all.',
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
			async getMembers(this: ILoadOptionsFunctions): Promise<INodePropertyOptions[]> {
				return await choices.call(this, 'members');
			},
			async getLabels(this: ILoadOptionsFunctions): Promise<INodePropertyOptions[]> {
				return await choices.call(this, 'labels');
			},
			async getProjects(this: ILoadOptionsFunctions): Promise<INodePropertyOptions[]> {
				return await choices.call(this, 'projects');
			},
		},
	};

	async execute(this: IExecuteFunctions): Promise<INodeExecutionData[][]> {
		const items = this.getInputData();
		const out: INodeExecutionData[] = [];
		for (let i = 0; i < items.length; i++) {
			try {
				const resource = this.getNodeParameter('resource', i) as string;
				const operation = this.getNodeParameter('operation', i) as string;
				const results = await run.call(this, i, resource, operation);
				for (const json of results) out.push({ json, pairedItem: { item: i } });
			} catch (error) {
				if (this.continueOnFail()) {
					out.push({ json: { error: (error as Error).message }, pairedItem: { item: i } });
					continue;
				}
				throw new NodeOperationError(this.getNode(), error as Error, { itemIndex: i });
			}
		}
		return [out];
	}
}

/** The issue fields a form sets, as the API takes them. */
function issueValues(fields: IDataObject): IDataObject {
	return {
		title: fields.title,
		description: fields.description,
		priority: fields.priority,
		state: fields.state,
		assignee_id: fields.assignee_id,
		labels: fields.labels,
		project: fields.project,
		due_date: day(fields.due_date),
	};
}

/** An issue as an answer: with its status also as `state_name`, and without long lists. */
function shown(kind: 'issue' | 'project', data: IDataObject): IDataObject {
	const out: IDataObject = { ...data, [`${kind}_id`]: data.id };
	for (const long of ['comments', 'relations', 'attachments', 'sub_issues']) delete out[long];
	const state = data.state as IDataObject | undefined;
	if (state && typeof state === 'object') out.state_name = state.name;
	return out;
}

async function run(
	this: IExecuteFunctions,
	i: number,
	resource: string,
	operation: string,
): Promise<IDataObject[]> {
	const get = (name: string, fallback: unknown = '') => this.getNodeParameter(name, i, fallback);
	const request = (
		method: 'GET' | 'POST' | 'PATCH',
		path: string,
		qs?: IDataObject,
		body?: IDataObject,
	) => trackletRequest.call(this, method, path, qs, body);
	const id = (v: unknown) => encodeURIComponent(String(v));

	if (resource === 'issue') {
		switch (operation) {
			case 'create': {
				const fields = get('additionalFields', {}) as IDataObject;
				const made = await request(
					'POST',
					'/issues',
					{},
					{
						team: get('team'),
						...issueValues({ title: get('title'), ...fields }),
					},
				);
				return [shown('issue', made)];
			}
			case 'update': {
				const fields = get('updateFields', {}) as IDataObject;
				const changed = await request(
					'PATCH',
					`/issues/${id(get('issue'))}`,
					{},
					issueValues(fields),
				);
				return [shown('issue', changed)];
			}
			case 'get':
				return [shown('issue', await request('GET', `/issues/${id(get('issue'))}`))];
			case 'changeStatus': {
				const moved = await request(
					'POST',
					`/issues/${id(get('issue'))}/state`,
					{},
					{ state: get('status') },
				);
				return [shown('issue', moved)];
			}
			case 'getAll': {
				const filters = get('filters', {}) as IDataObject;
				const { issues } = (await request('GET', '/issues', {
					...filters,
					limit: get('limit', 50),
				})) as { issues: IDataObject[] };
				return issues.map((issue) => shown('issue', issue));
			}
			case 'findOrCreate': {
				const title = String(get('title'));
				const { issues } = (await request('GET', '/issues', {
					title,
					team: get('team'),
					limit: 1,
				})) as { issues: IDataObject[] };
				if (issues.length > 0) return [{ ...shown('issue', issues[0]), created: false }];
				const fields = get('additionalFields', {}) as IDataObject;
				const made = await request(
					'POST',
					'/issues',
					{},
					{
						team: get('team'),
						...issueValues({ title, ...fields }),
					},
				);
				return [{ ...shown('issue', made), created: true }];
			}
		}
	}

	if (resource === 'comment' && operation === 'create') {
		const issue = String(get('issue'));
		const made = await request('POST', `/issues/${id(issue)}/comments`, {}, { body: get('body') });
		return [{ id: made.id, comment_id: made.id, issue, body: get('body') as string }];
	}

	if (resource === 'project') {
		const fields = get('projectFields', {}) as IDataObject;
		switch (operation) {
			case 'create':
				return [
					shown(
						'project',
						await request(
							'POST',
							'/projects',
							{},
							{
								name: get('name'),
								summary: fields.summary,
								status: fields.status,
								team: fields.team,
							},
						),
					),
				];
			case 'update':
				return [
					shown(
						'project',
						await request(
							'PATCH',
							`/projects/${id(get('project'))}`,
							{},
							{
								name: fields.name,
								summary: fields.summary,
								status: fields.status,
								lead_id: fields.lead_id,
								start_date: day(fields.start_date),
								target_date: day(fields.target_date),
							},
						),
					),
				];
			case 'getAll': {
				const { projects } = (await request('GET', '/projects')) as { projects: IDataObject[] };
				const wanted = String(get('exactName')).trim().toLowerCase();
				return projects
					.filter((p) => !wanted || String(p.name).trim().toLowerCase() === wanted)
					.map((p) => shown('project', p));
			}
		}
	}

	throw new NodeOperationError(this.getNode(), `Unknown operation: ${resource} ${operation}`, {
		itemIndex: i,
	});
}
