// What a trigger's sample and output fields say. A sample has the same keys as a live item
// (Zapier checks that), with the nested objects as the API gives them.

const issue = {
  id: '0192a3c4-1111-7000-8000-000000000011',
  issue_id: '0192a3c4-1111-7000-8000-000000000010',
  identifier: 'ENG-12',
  team_id: '0192a3c4-0000-7000-8000-000000000001',
  title: 'Crash when opening the inbox',
  description: 'It **crashes** right after sign-in.',
  state: { id: '0192a3c4-0000-7000-8000-0000000000a1', name: 'In Progress', kind: 2 },
  state_name: 'In Progress',
  state_id: '0192a3c4-0000-7000-8000-0000000000a1',
  priority: 2,
  assignee: 'Ada Lovelace',
  assignee_id: '0192a3c4-0000-7000-8000-000000000002',
  labels: ['Bug'],
  project: 'Launch',
  project_id: '0192a3c4-0000-7000-8000-000000000004',
  due_date: '2026-12-24',
  archived: false,
  deleted: false,
  created_at: 1796150000000,
  action: 'create',
  changed: [],
  changed_by: '0192a3c4-0000-7000-8000-000000000002',
  changed_at: 1796150000000,
};

const comment = {
  id: '0192a3c4-2222-7000-8000-000000000021',
  comment_id: '0192a3c4-2222-7000-8000-000000000020',
  issue_id: '0192a3c4-1111-7000-8000-000000000010',
  issue: 'ENG-12',
  parent_id: null,
  author_id: '0192a3c4-0000-7000-8000-000000000002',
  author: 'Ada Lovelace',
  body: 'Seen it on the latest build too.',
  created_at: 1796150100000,
  action: 'create',
  changed: [],
  changed_by: '0192a3c4-0000-7000-8000-000000000002',
  changed_at: 1796150100000,
};

const project = {
  id: '0192a3c4-3333-7000-8000-000000000031',
  project_id: '0192a3c4-0000-7000-8000-000000000004',
  name: 'Launch',
  summary: 'Everything for the first public release.',
  status: 'in_progress',
  lead: 'Ada Lovelace',
  start_date: '2026-12-01',
  target_date: '2027-01-31',
  issues: 14,
  done: 5,
  action: 'create',
  changed: [],
  changed_by: '0192a3c4-0000-7000-8000-000000000002',
  changed_at: 1796150200000,
};

const change = [
  { key: 'action', label: 'Action (create or update)' },
  { key: 'changed', label: 'Fields That Changed' },
  { key: 'changed_by', label: 'Changed By (Member ID)' },
  { key: 'changed_at', label: 'Changed At (Milliseconds)' },
];

const issueFields = [
  { key: 'id', label: 'Change ID' },
  { key: 'issue_id', label: 'Issue ID' },
  { key: 'identifier', label: 'Identifier' },
  { key: 'team_id', label: 'Team ID' },
  { key: 'title', label: 'Title' },
  { key: 'description', label: 'Description' },
  { key: 'state_name', label: 'Status' },
  { key: 'state_id', label: 'Status ID' },
  { key: 'priority', label: 'Priority (0 none, 1 urgent to 4 low)' },
  { key: 'assignee', label: 'Assignee' },
  { key: 'assignee_id', label: 'Assignee ID' },
  { key: 'labels', label: 'Labels' },
  { key: 'project', label: 'Project' },
  { key: 'due_date', label: 'Due Date' },
  { key: 'deleted', label: 'In the Trash' },
  ...change,
];

const commentFields = [
  { key: 'id', label: 'Change ID' },
  { key: 'comment_id', label: 'Comment ID' },
  { key: 'issue_id', label: 'Issue ID' },
  { key: 'issue', label: 'Issue Identifier' },
  { key: 'author', label: 'Author' },
  { key: 'body', label: 'Comment (Markdown)' },
  ...change,
];

const projectFields = [
  { key: 'id', label: 'Change ID' },
  { key: 'project_id', label: 'Project ID' },
  { key: 'name', label: 'Name' },
  { key: 'summary', label: 'Summary' },
  { key: 'status', label: 'Status' },
  { key: 'lead', label: 'Lead' },
  { key: 'start_date', label: 'Start Date' },
  { key: 'target_date', label: 'Target Date' },
  { key: 'issues', label: 'Issues' },
  { key: 'done', label: 'Done Issues' },
  ...change,
];

module.exports = { issue, comment, project, issueFields, commentFields, projectFields };
