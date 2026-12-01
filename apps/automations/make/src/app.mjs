// Tracklet for Make: every component of the custom app as data. `sections()` turns it into the
// strings Make stores (base, connection, RPCs, webhooks and modules, section by section) and
// `upload.mjs` writes them with the Make SDK. Nothing here is Make runtime code: the IML
// expressions are evaluated by Make.
//
// The listing serves the hosted server only (plan decision C0): the address is in `BASE`.

export const NAME = 'tracklet';
export const LABEL = 'Tracklet';
export const BASE = 'https://tracklet.tavren.app';
export const API = `${BASE}/api/v1`;
/** What the connection asks for: read and change issues, comment, and subscribe to events. */
export const SCOPES = 'read write comment webhooks';
/** Where Make sends the browser back to; the OAuth client of the app is registered with it. */
export const REDIRECT = 'https://www.make.com/oauth/cb/app';

const AUTH = { Authorization: 'Bearer {{connection.accessToken}}', Accept: 'application/json' };

// ---------------------------------------------------------------- base and connection

export const base = {
  baseUrl: API,
  headers: AUTH,
  response: {
    error: {
      message: '[{{statusCode}}] {{ifempty(body.error, "Tracklet did not accept the request")}}',
    },
  },
  log: {
    sanitize: ['request.headers.authorization'],
  },
};

const tokenData = {
  accessToken: '{{body.access_token}}',
  // A rotated refresh token replaces the old one; none sent means the old one still holds.
  refreshToken: '{{ifempty(body.refresh_token, data.refreshToken)}}',
  expires: '{{addSeconds(now, body.expires_in)}}',
};

const tokenBody = (extra) => ({
  client_id: '{{common.clientId}}',
  client_secret: '{{common.clientSecret}}',
  ...extra,
});

export const connection = {
  // The OAuth 2.1 sign-in of Tracklet: the server wants PKCE (S256) from every client, a
  // confidential one included, and rotates the refresh token at each use. The verifier is two
  // UUIDs because the server wants 43 to 128 characters and one UUID has 36.
  api: {
    authorize: {
      url: `${BASE}/oauth/authorize`,
      temp: { code_verifier: '{{uuid}}{{uuid}}' },
      qs: {
        client_id: '{{common.clientId}}',
        response_type: 'code',
        redirect_uri: '{{oauth.makeRedirectUri}}',
        scope: SCOPES,
        code_challenge: "{{base64url(sha256(temp.code_verifier, 'base64'))}}",
        code_challenge_method: 'S256',
      },
      response: { temp: { code: '{{query.code}}' } },
    },
    token: {
      url: `${BASE}/oauth/token`,
      method: 'POST',
      type: 'urlencoded',
      body: tokenBody({
        grant_type: 'authorization_code',
        code: '{{temp.code}}',
        redirect_uri: '{{oauth.makeRedirectUri}}',
        code_verifier: '{{temp.code_verifier}}',
      }),
      response: { data: tokenData },
    },
    info: {
      url: `${API}/me`,
      method: 'GET',
      headers: { Authorization: 'Bearer {{connection.accessToken}}', Accept: 'application/json' },
      response: {
        metadata: {
          type: 'text',
          value: '{{body.user.name}} in {{body.workspaces[1].name}}',
        },
      },
    },
    refresh: {
      condition: '{{data.expires < addMinutes(now, 5)}}',
      url: `${BASE}/oauth/token`,
      method: 'POST',
      type: 'urlencoded',
      body: tokenBody({ grant_type: 'refresh_token', refresh_token: '{{data.refreshToken}}' }),
      response: { data: tokenData },
    },
  },
  parameters: [],
  scopes: {
    read: 'Read issues, comments and projects',
    write: 'Create and change issues, comments and projects',
    comment: 'Comment',
    webhooks: 'Subscribe to events (instant triggers)',
  },
  scope: SCOPES.split(' '),
};

// ---------------------------------------------------------------- remote procedures

const picker = (path, label = '{{item.name}}', value = '{{item.id}}', limit = 500) => ({
  url: path,
  method: 'GET',
  response: { limit, iterate: `{{body.${path.slice(1)}}}`, output: { label, value } },
});

export const rpcs = {
  listTeams: { label: 'List Teams', api: picker('/teams', '{{item.name}} ({{item.key}})') },
  // Each status name once, whatever the team: the API reads a name in the issue's own team.
  listStates: { label: 'List Statuses', api: picker('/statuses', '{{item.name}}', '{{item.name}}') },
  listMembers: { label: 'List Members', api: picker('/members') },
  listLabels: { label: 'List Labels', api: picker('/labels') },
  listProjects: { label: 'List Projects', api: picker('/projects') },
};

// ---------------------------------------------------------------- fields

const PRIORITIES = [
  { label: 'No priority', value: 0 },
  { label: 'Urgent', value: 1 },
  { label: 'High', value: 2 },
  { label: 'Medium', value: 3 },
  { label: 'Low', value: 4 },
];

const PROJECT_STATUSES = [
  { label: 'Backlog', value: 'backlog' },
  { label: 'Planned', value: 'planned' },
  { label: 'In progress', value: 'in_progress' },
  { label: 'Completed', value: 'completed' },
  { label: 'Canceled', value: 'canceled' },
];

const select = (name, label, options, extra = {}) => ({ name, type: 'select', label, options, ...extra });
const text = (name, label, extra = {}) => ({ name, type: 'text', label, ...extra });

const f = {
  team: (required = true) =>
    select('team', 'Team', 'rpc://listTeams', {
      required,
      help: required ? 'The team that gets the issue.' : 'Leave empty for every team.',
    }),
  state: (help = 'Leave empty to keep it as it is.') => select('state', 'Status', 'rpc://listStates', { help }),
  issue: () => text('issue', 'Issue', { required: true, help: 'The identifier, such as ENG-12, or the ID of the issue.' }),
  assignee: () => select('assignee_id', 'Assignee', 'rpc://listMembers'),
  labels: () => ({
    name: 'labels',
    type: 'array',
    label: 'Labels',
    spec: { type: 'select', options: 'rpc://listLabels' },
  }),
  project: (help) => select('project', 'Project', 'rpc://listProjects', help ? { help } : {}),
  priority: () => select('priority', 'Priority', PRIORITIES),
  dueDate: () => text('due_date', 'Due date', { help: 'The day, as YYYY-MM-DD.' }),
  description: (help = 'Markdown.') => text('description', 'Description', { multiline: true, help }),
  projectStatus: (label = 'Status') => select('status', label, PROJECT_STATUSES),
  limit: (max = 200) => ({
    name: 'limit',
    type: 'uinteger',
    label: 'Limit',
    required: true,
    default: 50,
    validate: { min: 1, max },
    help: 'The most results one run returns.',
  }),
};

// ---------------------------------------------------------------- output interfaces

const issueInterface = [
  text('id', 'ID'),
  text('identifier', 'Identifier'),
  text('team_id', 'Team ID'),
  text('title', 'Title'),
  text('description', 'Description'),
  {
    name: 'state',
    type: 'collection',
    label: 'Status',
    spec: [text('id', 'ID'), text('name', 'Name'), { name: 'kind', type: 'integer', label: 'Kind' }],
  },
  { name: 'priority', type: 'integer', label: 'Priority (0 none, 1 urgent to 4 low)' },
  text('assignee', 'Assignee'),
  text('assignee_id', 'Assignee ID'),
  { name: 'labels', type: 'array', label: 'Labels', spec: { type: 'text' } },
  text('project', 'Project'),
  text('project_id', 'Project ID'),
  text('due_date', 'Due date'),
  { name: 'archived', type: 'boolean', label: 'Archived' },
  { name: 'created_at', type: 'number', label: 'Created at (milliseconds)' },
];

const commentInterface = [
  text('id', 'ID'),
  text('issue_id', 'Issue ID'),
  text('issue', 'Issue'),
  text('parent_id', 'Parent comment ID'),
  text('author_id', 'Author ID'),
  text('author', 'Author'),
  text('body', 'Comment (Markdown)'),
  { name: 'created_at', type: 'number', label: 'Created at (milliseconds)' },
];

const projectInterface = [
  text('id', 'ID'),
  text('name', 'Name'),
  text('summary', 'Summary'),
  text('status', 'Status'),
  text('lead', 'Lead'),
  text('start_date', 'Start date'),
  text('target_date', 'Target date'),
  { name: 'issues', type: 'integer', label: 'Issues' },
  { name: 'done', type: 'integer', label: 'Done issues' },
];

const issueSample = {
  id: '0192a3c4-1111-7000-8000-000000000010',
  identifier: 'ENG-12',
  team_id: '0192a3c4-0000-7000-8000-000000000001',
  title: 'Crash when opening the inbox',
  description: 'It **crashes** right after sign-in.',
  state: { id: '0192a3c4-0000-7000-8000-0000000000a1', name: 'In Progress', kind: 2 },
  priority: 2,
  assignee: 'Ada Lovelace',
  assignee_id: '0192a3c4-0000-7000-8000-000000000002',
  labels: ['Bug'],
  project: 'Launch',
  project_id: '0192a3c4-0000-7000-8000-000000000004',
  due_date: '2026-12-24',
  archived: false,
  created_at: 1796150000000,
};

const commentSample = {
  id: '0192a3c4-2222-7000-8000-000000000020',
  issue_id: '0192a3c4-1111-7000-8000-000000000010',
  issue: 'ENG-12',
  parent_id: null,
  author_id: '0192a3c4-0000-7000-8000-000000000002',
  author: 'Ada Lovelace',
  body: 'Seen it on the latest build too.',
  created_at: 1796150100000,
};

const projectSample = {
  id: '0192a3c4-0000-7000-8000-000000000004',
  name: 'Launch',
  summary: 'Everything for the first public release.',
  status: 'in_progress',
  lead: 'Ada Lovelace',
  start_date: '2026-12-01',
  target_date: '2027-01-31',
  issues: 14,
  done: 5,
};

// ---------------------------------------------------------------- webhooks (instant triggers)

const changeInterface = (kind, itemInterface) => [
  text('id', 'Change ID'),
  text('event', 'Event'),
  text('action', 'Action (create or update)'),
  { name: 'changed', type: 'array', label: 'Fields that changed', spec: { type: 'text' } },
  text('actor_id', 'Changed by (member ID)'),
  { name: 'created_at', type: 'number', label: 'Changed at (milliseconds)' },
  { name: 'data', type: 'collection', label: kind, spec: itemInterface },
];

const changeOutput = {
  id: '{{body.id}}',
  event: '{{body.event}}',
  action: '{{body.action}}',
  changed: '{{body.changed}}',
  actor_id: '{{body.actor_id}}',
  created_at: '{{body.created_at}}',
  data: '{{body.data}}',
};

const actionsField = select(
  'actions',
  'Watch',
  [
    { label: 'New ones', value: 'create' },
    { label: 'Changes to existing ones', value: 'update' },
  ],
  { required: true, multiple: true, default: ['create'], help: 'What starts the scenario.' },
);

const attachBody = (kind, extra = {}) => ({
  url: '{{webhook.url}}',
  events: [kind],
  actions: '{{parameters.actions}}',
  ...extra,
});

const webhook = (kind, parameters, attachExtra) => ({
  // One subscription at Tracklet per webhook of the scenario, removed when the webhook is.
  api: { output: changeOutput },
  parameters: [actionsField, ...parameters],
  attach: {
    url: '/webhooks',
    method: 'POST',
    headers: AUTH,
    body: attachBody(kind, attachExtra),
    response: { data: { externalHookId: '{{body.id}}', secret: '{{body.secret}}' } },
  },
  detach: {
    url: '/webhooks/{{webhook.externalHookId}}',
    method: 'DELETE',
    headers: AUTH,
    // A subscription that is gone already is what was asked for.
    response: { valid: { condition: '{{statusCode < 300 || statusCode === 404}}' } },
  },
});

const statusChanged = {
  name: 'statusChanged',
  type: 'boolean',
  label: 'Only when the status changes',
  help: 'Skip changes of the title, the description and the like.',
};

export const webhooks = {
  issues: {
    label: 'Issues',
    ...webhook(
      'issue',
      [f.team(false), f.state('Only issues in this status after the change. Leave empty for any.'), statusChanged],
      {
        team: '{{parameters.team}}',
        state: '{{parameters.state}}',
        changed: "{{if(parameters.statusChanged, 'state_id', '')}}",
      },
    ),
  },
  comments: {
    label: 'Comments',
    ...webhook('comment', [f.team(false), f.state('Only comments on issues in this status.')], {
      team: '{{parameters.team}}',
      state: '{{parameters.state}}',
    }),
  },
  projects: {
    label: 'Projects',
    ...webhook('project', [f.projectStatus('Only projects with this status after the change')], {
      status: '{{parameters.status}}',
    }),
  },
};

// ---------------------------------------------------------------- modules

const reply = (output) => ({ response: { output } });

const issueBody = (title = '{{parameters.title}}') => ({
  title,
  description: '{{parameters.description}}',
  priority: '{{parameters.priority}}',
  state: '{{parameters.state}}',
  assignee_id: '{{parameters.assignee_id}}',
  labels: '{{parameters.labels}}',
  project: '{{parameters.project}}',
  due_date: '{{parameters.due_date}}',
});

/** `kind` is what Make calls the module: action, search, instant or universal. */
const module = (kind, label, description, parts) => ({ kind, label, description, ...parts });

const trigger = (webhookName, label, description, itemInterface, sample, noun) =>
  module('instant', label, description, {
    webhook: webhookName,
    api: {},
    parameters: [],
    expect: [],
    interface: changeInterface(noun, itemInterface),
    samples: { ...changeSample(noun, sample) },
  });

const changeSample = (noun, sample) => ({
  id: '0192a3c4-9999-7000-8000-000000000099',
  event: noun.toLowerCase(),
  action: 'create',
  changed: [],
  actor_id: '0192a3c4-0000-7000-8000-000000000002',
  created_at: 1796150000000,
  data: sample,
});

export const modules = {
  watchIssues: trigger(
    'issues',
    'Watch Issues',
    'Triggers when an issue is created or changed',
    issueInterface,
    issueSample,
    'Issue',
  ),
  watchComments: trigger(
    'comments',
    'Watch Comments',
    'Triggers when a comment is added to an issue',
    commentInterface,
    commentSample,
    'Comment',
  ),
  watchProjects: trigger(
    'projects',
    'Watch Projects',
    'Triggers when a project is created or changed',
    projectInterface,
    projectSample,
    'Project',
  ),

  createIssue: module('action', 'Create an Issue', 'Creates a new issue', {
    api: { url: '/issues', method: 'POST', body: { team: '{{parameters.team}}', ...issueBody() }, ...reply('{{body}}') },
    parameters: [],
    expect: [
      f.team(),
      text('title', 'Title', { required: true }),
      f.description(),
      f.priority(),
      f.state('Leave empty for the first “to do” status of the team.'),
      f.assignee(),
      f.labels(),
      f.project(),
      f.dueDate(),
    ],
    interface: issueInterface,
    samples: issueSample,
  }),
  updateIssue: module('action', 'Update an Issue', 'Changes an issue; what is left empty stays as it is', {
    api: {
      url: '/issues/{{encodeURL(parameters.issue)}}',
      method: 'PATCH',
      body: issueBody('{{parameters.title}}'),
      ...reply('{{body}}'),
    },
    parameters: [],
    expect: [
      f.issue(),
      text('title', 'Title'),
      f.description('Markdown. Replaces the description.'),
      f.priority(),
      f.state(),
      f.assignee(),
      f.labels(),
      f.project('Type “none” to take the issue out of its project.'),
      f.dueDate(),
    ],
    interface: issueInterface,
    samples: issueSample,
  }),
  changeIssueStatus: module('action', 'Change the Status of an Issue', 'Moves an issue to another status', {
    api: {
      url: '/issues/{{encodeURL(parameters.issue)}}/state',
      method: 'POST',
      body: { state: '{{parameters.state}}' },
      ...reply('{{body}}'),
    },
    parameters: [],
    expect: [f.issue(), { ...f.state(), required: true, help: undefined }],
    interface: issueInterface,
    samples: issueSample,
  }),
  getIssue: module('action', 'Get an Issue', 'Reads one issue', {
    api: { url: '/issues/{{encodeURL(parameters.issue)}}', method: 'GET', ...reply('{{body}}') },
    parameters: [],
    expect: [f.issue()],
    interface: issueInterface,
    samples: issueSample,
  }),
  addComment: module('action', 'Add a Comment to an Issue', 'Adds a comment to an issue', {
    api: {
      url: '/issues/{{encodeURL(parameters.issue)}}/comments',
      method: 'POST',
      body: { body: '{{parameters.body}}' },
      response: { output: { id: '{{body.id}}', issue: '{{parameters.issue}}', body: '{{parameters.body}}' } },
    },
    parameters: [],
    expect: [f.issue(), text('body', 'Comment', { required: true, multiline: true, help: 'Markdown.' })],
    interface: [text('id', 'Comment ID'), text('issue', 'Issue'), text('body', 'Comment')],
    samples: { id: commentSample.id, issue: 'ENG-12', body: commentSample.body },
  }),
  createProject: module('action', 'Create a Project', 'Creates a new project', {
    api: {
      url: '/projects',
      method: 'POST',
      body: {
        name: '{{parameters.name}}',
        summary: '{{parameters.summary}}',
        status: '{{parameters.status}}',
        team: '{{parameters.team}}',
      },
      ...reply('{{body}}'),
    },
    parameters: [],
    expect: [
      text('name', 'Name', { required: true }),
      text('summary', 'Summary', { multiline: true }),
      f.projectStatus(),
      f.team(false),
    ],
    interface: projectInterface,
    samples: projectSample,
  }),
  updateProject: module('action', 'Update a Project', 'Changes a project; what is left empty stays as it is', {
    api: {
      url: '/projects/{{encodeURL(parameters.project)}}',
      method: 'PATCH',
      body: {
        name: '{{parameters.name}}',
        summary: '{{parameters.summary}}',
        status: '{{parameters.status}}',
        lead_id: '{{parameters.lead_id}}',
        start_date: '{{parameters.start_date}}',
        target_date: '{{parameters.target_date}}',
      },
      ...reply('{{body}}'),
    },
    parameters: [],
    expect: [
      { ...f.project(), required: true, mode: 'edit' },
      text('name', 'New name'),
      text('summary', 'Summary', { multiline: true }),
      f.projectStatus(),
      select('lead_id', 'Lead', 'rpc://listMembers', { help: 'Type “none” to clear the lead.' }),
      text('start_date', 'Start date', { help: 'The day, as YYYY-MM-DD.' }),
      text('target_date', 'Target date', { help: 'The day, as YYYY-MM-DD.' }),
    ],
    interface: projectInterface,
    samples: projectSample,
  }),

  searchIssues: module('search', 'Search Issues', 'Finds issues by status, team, exact title or text', {
    api: {
      url: '/issues',
      method: 'GET',
      qs: {
        team: '{{parameters.team}}',
        state: '{{parameters.state}}',
        title: '{{parameters.title}}',
        q: '{{parameters.q}}',
        open: '{{parameters.open}}',
        limit: '{{min(parameters.limit, 200)}}',
      },
      response: { iterate: '{{body.issues}}', output: '{{item}}', limit: '{{parameters.limit}}' },
    },
    parameters: [],
    expect: [
      f.team(false),
      f.state('Only issues in this status.'),
      text('title', 'Exact title', { help: 'The whole title, ignoring capitals.' }),
      text('q', 'Text', { help: 'In the title, the description or a comment.' }),
      { name: 'open', type: 'boolean', label: 'Open issues only', help: 'Leave out done and canceled issues.' },
      f.limit(),
    ],
    interface: issueInterface,
    samples: issueSample,
  }),
  searchProjects: module('search', 'Search Projects', 'Lists the projects of the workspace', {
    api: {
      url: '/projects',
      method: 'GET',
      response: { iterate: '{{body.projects}}', output: '{{item}}', limit: '{{parameters.limit}}' },
    },
    parameters: [],
    expect: [f.limit()],
    interface: projectInterface,
    samples: projectSample,
  }),

  makeApiCall: module('universal', 'Make an API Call', 'Calls any address of the Tracklet API (/api/v1) with your connection', {
    api: {
      url: '{{parameters.url}}',
      method: '{{parameters.method}}',
      headers: '{{parameters.headers}}',
      qs: '{{parameters.qs}}',
      body: '{{parameters.body}}',
      response: {
        output: { statusCode: '{{statusCode}}', headers: '{{headers}}', body: '{{body}}' },
      },
    },
    parameters: [],
    expect: [
      text('url', 'URL', {
        required: true,
        help: 'Relative to /api/v1 (hosted at tracklet.tavren.app), for example /issues or /teams. The API is described at /docs/api/v1.openapi.json in the Tracklet repository.',
      }),
      select(
        'method',
        'Method',
        ['GET', 'POST', 'PATCH', 'DELETE'].map((m) => ({ label: m, value: m })),
        { required: true, default: 'GET' },
      ),
      { name: 'headers', type: 'array', label: 'Headers', spec: [text('key', 'Key'), text('value', 'Value')] },
      { name: 'qs', type: 'array', label: 'Query string', spec: [text('key', 'Key'), text('value', 'Value')] },
      text('body', 'Body', { multiline: true, help: 'JSON.' }),
    ],
    interface: [
      { name: 'statusCode', type: 'integer', label: 'Status code' },
      { name: 'headers', type: 'collection', label: 'Headers' },
      { name: 'body', type: 'any', label: 'Body' },
    ],
    samples: { statusCode: 200, headers: {}, body: {} },
  }),
};

// ---------------------------------------------------------------- serialisation

/** Make stores a section as text. */
export const text_of = (section) => `${JSON.stringify(section, null, 2)}\n`;

/** Every section of the app, as the text Make stores, keyed by component. */
export function sections() {
  return {
    base: text_of(base),
    connection: {
      api: text_of(connection.api),
      parameters: text_of(connection.parameters),
      scopes: text_of(connection.scopes),
      scope: text_of(connection.scope),
    },
    rpcs: Object.fromEntries(
      Object.entries(rpcs).map(([name, r]) => [
        name,
        { label: r.label, api: text_of(r.api), parameters: text_of([]) },
      ]),
    ),
    webhooks: Object.fromEntries(
      Object.entries(webhooks).map(([name, w]) => [
        name,
        {
          label: w.label,
          api: text_of(w.api),
          parameters: text_of(w.parameters),
          attach: text_of(w.attach),
          detach: text_of(w.detach),
        },
      ]),
    ),
    modules: Object.fromEntries(
      Object.entries(modules).map(([name, m]) => [
        name,
        {
          kind: m.kind,
          label: m.label,
          description: m.description,
          webhook: m.webhook,
          api: text_of(m.api),
          parameters: text_of(m.parameters),
          expect: text_of(m.expect),
          interface: text_of(m.interface),
          samples: text_of(m.samples),
        },
      ]),
    ),
  };
}
