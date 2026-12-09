// Input fields shared by triggers, actions and searches.

const PRIORITIES = { 0: 'No priority', 1: 'Urgent', 2: 'High', 3: 'Medium', 4: 'Low' };
const PROJECT_STATUSES = {
  backlog: 'Backlog',
  planned: 'Planned',
  in_progress: 'In progress',
  completed: 'Completed',
  canceled: 'Canceled',
};

const team = (required = false, help) => ({
  key: 'team',
  label: 'Team',
  required,
  dynamic: 'team_list.id.name',
  helpText: help || 'Leave empty for every team.',
});

const state = (help) => ({
  key: 'state',
  label: 'Status',
  dynamic: 'state_list.id.name',
  helpText: help,
});

const issue = (help) => ({
  key: 'issue',
  label: 'Issue',
  required: true,
  search: 'find_issue.identifier',
  helpText: help || 'The identifier of the issue, such as ENG-12.',
});

const assignee = {
  key: 'assignee_id',
  label: 'Assignee',
  dynamic: 'member_list.id.name',
};

const labels = {
  key: 'labels',
  label: 'Labels',
  list: true,
  dynamic: 'label_list.id.name',
};

const project = {
  key: 'project',
  label: 'Project',
  dynamic: 'project_list.id.name',
};

const priority = { key: 'priority', label: 'Priority', choices: PRIORITIES };

const dueDate = {
  key: 'due_date',
  label: 'Due Date',
  type: 'datetime',
  helpText: 'Only the day counts.',
};

const projectStatus = (label = 'Status') => ({
  key: 'status',
  label,
  choices: PROJECT_STATUSES,
});

/** `YYYY-MM-DD` of a date Zapier gives in any of its formats; empty stays empty. */
function day(value) {
  if (!value) return undefined;
  const text = String(value).trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
  const parsed = new Date(text);
  return Number.isNaN(parsed.getTime()) ? text : parsed.toISOString().slice(0, 10);
}

module.exports = {
  PRIORITIES,
  PROJECT_STATUSES,
  team,
  state,
  issue,
  assignee,
  labels,
  project,
  priority,
  dueDate,
  projectStatus,
  day,
};
