// Instant triggers: REST hooks over /api/v1/webhooks, each with a polling list (the same items)
// that Zapier shows as samples. A hook is subscribed when a Zap turns on and removed when it
// turns off; the server does not send a Zap what its own connection changed, so a Zap that
// creates an issue from a new issue does not loop.
const { call } = require('../lib/api');
const { fromDelivery } = require('../lib/shape');
const fields = require('../lib/fields');
const samples = require('./samples');

const list = (value) => (value === undefined || value === null || value === '' ? [] : [].concat(value));

/** What the subscription asks of the server, from what the Zap's form says. */
function subscription(event, action, input, url) {
  return {
    url,
    events: [event],
    actions: [action],
    team: input.team || undefined,
    state: list(input.state),
    status: list(input.status),
    changed: input.status_changed ? ['state_id'] : [],
  };
}

/** The same filters as a polling list's query. */
function query(action, input) {
  return {
    action,
    team: input.team,
    state: list(input.state).join(','),
    status: list(input.status).join(','),
    changed: input.status_changed ? 'state_id' : undefined,
  };
}

function hook({ key, noun, label, description, event, action, inputFields, sample, outputFields }) {
  return {
    key,
    noun,
    display: { label, description },
    operation: {
      type: 'hook',
      inputFields,
      performSubscribe: (z, bundle) =>
        call(z, 'POST', '/webhooks', { body: subscription(event, action, bundle.inputData, bundle.targetUrl) }),
      performUnsubscribe: async (z, bundle) => {
        // A hook that is already gone is what was asked for.
        await call(z, 'DELETE', `/webhooks/${encodeURIComponent(bundle.subscribeData.id)}`, { allow: [404] });
        return { removed: true };
      },
      perform: (z, bundle) => {
        const delivery = bundle.cleanedRequest;
        return delivery && typeof delivery === 'object' && delivery.data ? [fromDelivery(delivery)] : [];
      },
      performList: async (z, bundle) => {
        const { items } = await call(z, 'GET', `/triggers/${event}`, { params: query(action, bundle.inputData) });
        return items.map(fromDelivery);
      },
      sample,
      outputFields,
    },
  };
}

const statusChanged = {
  key: 'status_changed',
  label: 'Only When the Status Changes',
  type: 'boolean',
  helpText: 'Skip updates of the title, the description and the like.',
};

const newIssue = hook({
  key: 'new_issue',
  noun: 'Issue',
  label: 'New Issue',
  description: 'Triggers when a new issue is created.',
  event: 'issue',
  action: 'create',
  inputFields: [
    fields.team(false, 'Only issues of this team. Leave empty for every team.'),
    fields.state('Only issues created in this status. Leave empty for any.'),
  ],
  sample: samples.issue,
  outputFields: samples.issueFields,
});

const updatedIssue = hook({
  key: 'updated_issue',
  noun: 'Issue',
  label: 'Updated Issue',
  description: 'Triggers when an issue changes: its status, assignee, title or anything else.',
  event: 'issue',
  action: 'update',
  inputFields: [
    fields.team(false, 'Only issues of this team. Leave empty for every team.'),
    fields.state('Only issues that are in this status after the change. Leave empty for any.'),
    statusChanged,
  ],
  sample: { ...samples.issue, action: 'update', changed: ['state_id'] },
  outputFields: samples.issueFields,
});

const newComment = hook({
  key: 'new_comment',
  noun: 'Comment',
  label: 'New Comment',
  description: 'Triggers when a comment is added to an issue.',
  event: 'comment',
  action: 'create',
  inputFields: [
    fields.team(false, 'Only comments on issues of this team. Leave empty for every team.'),
    fields.state('Only comments on issues in this status. Leave empty for any.'),
  ],
  sample: samples.comment,
  outputFields: samples.commentFields,
});

const newProject = hook({
  key: 'new_project',
  noun: 'Project',
  label: 'New Project',
  description: 'Triggers when a new project is created.',
  event: 'project',
  action: 'create',
  inputFields: [fields.projectStatus('Only projects created with this status. Leave empty for any.')],
  sample: samples.project,
  outputFields: samples.projectFields,
});

const updatedProject = hook({
  key: 'updated_project',
  noun: 'Project',
  label: 'Updated Project',
  description: 'Triggers when a project changes: its status, lead, dates or anything else.',
  event: 'project',
  action: 'update',
  inputFields: [fields.projectStatus('Only projects with this status after the change. Leave empty for any.')],
  sample: { ...samples.project, action: 'update', changed: ['state'] },
  outputFields: samples.projectFields,
});

module.exports = { newIssue, updatedIssue, newComment, newProject, updatedProject, subscription, query };
