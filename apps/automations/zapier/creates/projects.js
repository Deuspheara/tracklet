// Actions on projects: create and update.
const { call } = require('../lib/api');
const { plain } = require('../lib/shape');
const fields = require('../lib/fields');

const out = (data) => plain('project', data);

const projectFields = [
  { key: 'project_id', label: 'Project ID' },
  { key: 'name', label: 'Name' },
  { key: 'summary', label: 'Summary' },
  { key: 'status', label: 'Status' },
  { key: 'lead', label: 'Lead' },
  { key: 'start_date', label: 'Start Date' },
  { key: 'target_date', label: 'Target Date' },
];

const sample = {
  id: '0192a3c4-0000-7000-8000-000000000004',
  project_id: '0192a3c4-0000-7000-8000-000000000004',
  name: 'Launch',
  summary: 'Everything for the first public release.',
  status: 'in_progress',
  lead: 'Ada Lovelace',
  start_date: '2026-12-01',
  target_date: '2027-01-31',
};

const create = {
  key: 'create_project',
  noun: 'Project',
  display: { label: 'Create Project', description: 'Creates a new project.' },
  operation: {
    inputFields: [
      { key: 'name', label: 'Name', required: true },
      { key: 'summary', label: 'Summary', type: 'text' },
      fields.projectStatus('Leave empty for Planned.'),
      fields.team(false, 'The team the project belongs to.'),
    ],
    perform: async (z, bundle) =>
      out(
        await call(z, 'POST', '/projects', {
          body: {
            name: bundle.inputData.name,
            summary: bundle.inputData.summary,
            status: bundle.inputData.status,
            team: bundle.inputData.team,
          },
        }),
      ),
    sample,
    outputFields: projectFields,
  },
};

const update = {
  key: 'update_project',
  noun: 'Project',
  display: { label: 'Update Project', description: 'Changes a project. What is left empty stays as it is.' },
  operation: {
    inputFields: [
      { ...fields.project, label: 'Project', required: true, helpText: 'Choose it, or give its name or ID.' },
      { key: 'name', label: 'New Name' },
      { key: 'summary', label: 'Summary', type: 'text' },
      fields.projectStatus(),
      { key: 'lead_id', label: 'Lead', dynamic: 'member_list.id.name', helpText: 'Type “none” to clear the lead.' },
      { key: 'start_date', label: 'Start Date', type: 'datetime' },
      { key: 'target_date', label: 'Target Date', type: 'datetime' },
    ],
    perform: async (z, bundle) => {
      const i = bundle.inputData;
      return out(
        await call(z, 'PATCH', `/projects/${encodeURIComponent(i.project)}`, {
          body: {
            name: i.name,
            summary: i.summary,
            status: i.status,
            lead_id: i.lead_id,
            start_date: fields.day(i.start_date),
            target_date: fields.day(i.target_date),
          },
        }),
      );
    },
    sample,
    outputFields: projectFields,
  },
};

module.exports = { create, update };
