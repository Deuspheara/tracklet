// Searches, which "find or create" actions are made of.
const { call } = require('../lib/api');
const { plain } = require('../lib/shape');
const fields = require('../lib/fields');
const issues = require('../creates/issues');
const projects = require('../creates/projects');

/** A found issue as a flat item, without the lists a search does not need. */
const found = (data) => {
  const { comments, relations, attachments, sub_issues: subs, ...rest } = data;
  return plain('issue', rest);
};

const issue = {
  key: 'find_issue',
  noun: 'Issue',
  display: {
    label: 'Find Issue',
    description: 'Finds an issue by its identifier, its exact title or some text.',
  },
  operation: {
    inputFields: [
      { key: 'identifier', label: 'Identifier', helpText: 'Such as ENG-12.' },
      { key: 'title', label: 'Exact Title', helpText: 'The whole title, ignoring capitals.' },
      { key: 'query', label: 'Text', helpText: 'In the title, the description or a comment.' },
      fields.team(false, 'Only issues of this team.'),
      fields.state('Only issues in this status.'),
    ],
    perform: async (z, bundle) => {
      const { identifier, title, query, team, state } = bundle.inputData;
      if (!identifier && !title && !query) {
        throw new z.errors.HaltedError('Give an identifier, an exact title or some text to look for.');
      }
      if (identifier) {
        const data = await call(z, 'GET', `/issues/${encodeURIComponent(identifier)}`, { allow: [404] });
        return data ? [found(data)] : [];
      }
      const { issues: hits } = await call(z, 'GET', '/issues', {
        params: { title, q: query, team, state, limit: 10 },
      });
      return hits.map(found);
    },
    sample: issues.create.operation.sample,
    outputFields: issues.create.operation.outputFields,
  },
};

const project = {
  key: 'find_project',
  noun: 'Project',
  display: { label: 'Find Project', description: 'Finds a project by its exact name.' },
  operation: {
    inputFields: [{ key: 'name', label: 'Exact Name', required: true, helpText: 'The whole name, ignoring capitals.' }],
    perform: async (z, bundle) => {
      const wanted = String(bundle.inputData.name).trim().toLowerCase();
      const { projects: all } = await call(z, 'GET', '/projects');
      return all.filter((p) => p.name.trim().toLowerCase() === wanted).map((p) => plain('project', p));
    },
    sample: projects.create.operation.sample,
    outputFields: projects.create.operation.outputFields,
  },
};

const findOrCreateIssue = {
  // The key is the search's: Zapier pairs a search with the action that makes what it did not find.
  key: 'find_issue',
  display: {
    label: 'Find or Create Issue',
    description: 'Finds an issue by its identifier or exact title, or creates it when there is none.',
  },
  search: 'find_issue',
  create: 'create_issue',
};

const findOrCreateProject = {
  key: 'find_project',
  display: {
    label: 'Find or Create Project',
    description: 'Finds a project by its exact name, or creates it when there is none.',
  },
  search: 'find_project',
  create: 'create_project',
};

module.exports = { issue, project, findOrCreateIssue, findOrCreateProject };
