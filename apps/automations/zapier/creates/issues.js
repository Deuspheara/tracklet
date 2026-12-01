// Actions on issues: create, update, change the status, comment.
const { call } = require('../lib/api');
const { plain } = require('../lib/shape');
const fields = require('../lib/fields');

const out = (data) => plain('issue', data);

const issueFields = [
  { key: 'issue_id', label: 'Issue ID' },
  { key: 'identifier', label: 'Identifier' },
  { key: 'title', label: 'Title' },
  { key: 'description', label: 'Description' },
  { key: 'state_name', label: 'Status' },
  { key: 'priority', label: 'Priority' },
  { key: 'assignee', label: 'Assignee' },
  { key: 'labels', label: 'Labels' },
  { key: 'project', label: 'Project' },
  { key: 'due_date', label: 'Due Date' },
];

const sample = {
  id: '0192a3c4-1111-7000-8000-000000000010',
  issue_id: '0192a3c4-1111-7000-8000-000000000010',
  identifier: 'ENG-12',
  title: 'Crash when opening the inbox',
  description: 'It **crashes** right after sign-in.',
  state: { id: '0192a3c4-0000-7000-8000-0000000000a1', name: 'In Progress', kind: 2 },
  state_name: 'In Progress',
  state_id: '0192a3c4-0000-7000-8000-0000000000a1',
  priority: 2,
  assignee: 'Ada Lovelace',
  labels: ['Bug'],
  project: 'Launch',
  due_date: '2026-12-24',
};

/** The fields of an issue a form may set, as the API takes them. */
function values(input) {
  return {
    title: input.title,
    description: input.description,
    priority: input.priority === undefined || input.priority === '' ? undefined : Number(input.priority),
    state: input.state,
    assignee_id: input.assignee_id,
    labels: input.labels,
    project: input.project,
    due_date: fields.day(input.due_date),
  };
}

const create = {
  key: 'create_issue',
  noun: 'Issue',
  display: { label: 'Create Issue', description: 'Creates a new issue.' },
  operation: {
    inputFields: [
      fields.team(true, 'The team that gets the issue.'),
      { key: 'title', label: 'Title', required: true },
      { key: 'description', label: 'Description', type: 'text', helpText: 'Markdown.' },
      fields.priority,
      fields.state('Leave empty for the team’s first “to do” status.'),
      fields.assignee,
      fields.labels,
      fields.project,
      fields.dueDate,
    ],
    perform: async (z, bundle) =>
      out(await call(z, 'POST', '/issues', { body: { team: bundle.inputData.team, ...values(bundle.inputData) } })),
    sample,
    outputFields: issueFields,
  },
};

const update = {
  key: 'update_issue',
  noun: 'Issue',
  display: {
    label: 'Update Issue',
    description: 'Changes an issue. What is left empty stays as it is.',
  },
  operation: {
    inputFields: [
      fields.issue(),
      { key: 'title', label: 'Title' },
      { key: 'description', label: 'Description', type: 'text', helpText: 'Markdown. Replaces the description.' },
      fields.priority,
      fields.state(),
      fields.assignee,
      { ...fields.labels, helpText: 'Replaces the labels of the issue.' },
      { ...fields.project, helpText: 'Type “none” to take the issue out of its project.' },
      { ...fields.dueDate, helpText: 'Only the day counts.' },
    ],
    perform: async (z, bundle) =>
      out(
        await call(z, 'PATCH', `/issues/${encodeURIComponent(bundle.inputData.issue)}`, {
          body: values(bundle.inputData),
        }),
      ),
    sample,
    outputFields: issueFields,
  },
};

const changeState = {
  key: 'change_issue_status',
  noun: 'Issue',
  display: { label: 'Change Issue Status', description: 'Moves an issue to another status.' },
  operation: {
    inputFields: [fields.issue(), { ...fields.state(), required: true }],
    perform: async (z, bundle) =>
      out(
        await call(z, 'POST', `/issues/${encodeURIComponent(bundle.inputData.issue)}/state`, {
          body: { state: bundle.inputData.state },
        }),
      ),
    sample,
    outputFields: issueFields,
  },
};

const comment = {
  key: 'create_comment',
  noun: 'Comment',
  display: { label: 'Add Comment to Issue', description: 'Adds a comment to an issue.' },
  operation: {
    inputFields: [fields.issue(), { key: 'body', label: 'Comment', type: 'text', required: true, helpText: 'Markdown.' }],
    perform: async (z, bundle) => {
      const made = await call(z, 'POST', `/issues/${encodeURIComponent(bundle.inputData.issue)}/comments`, {
        body: { body: bundle.inputData.body },
      });
      return { id: made.id, comment_id: made.id, issue: bundle.inputData.issue, body: bundle.inputData.body };
    },
    sample: {
      id: '0192a3c4-2222-7000-8000-000000000020',
      comment_id: '0192a3c4-2222-7000-8000-000000000020',
      issue: 'ENG-12',
      body: 'Seen it on the latest build too.',
    },
    outputFields: [
      { key: 'comment_id', label: 'Comment ID' },
      { key: 'issue', label: 'Issue' },
      { key: 'body', label: 'Comment' },
    ],
  },
};

module.exports = { create, update, changeState, comment, values };
