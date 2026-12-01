// The choices of the dropdowns (teams, statuses, people, labels, projects), as hidden triggers.
const { call } = require('../lib/api');

const hidden = (key, noun, perform, sample) => ({
  key,
  noun,
  display: { label: `New ${noun}`, description: `Triggers when a ${noun.toLowerCase()} is added.`, hidden: true },
  operation: { type: 'polling', perform, sample },
});

const teams = hidden(
  'team_list',
  'Team',
  async (z) => {
    const { teams } = await call(z, 'GET', '/teams');
    return teams.map((t) => ({ id: t.id, name: `${t.name} (${t.key})`, key: t.key }));
  },
  { id: '0192a3c4-0000-7000-8000-000000000001', name: 'Engineering (ENG)', key: 'ENG' },
);

// The value is the name: the API reads it in the issue's own team, so a status of another team
// can never be picked by mistake, and one name stands for that status in every team.
const states = hidden(
  'state_list',
  'Status',
  async (z) => {
    const { teams } = await call(z, 'GET', '/teams');
    const seen = new Map();
    for (const team of teams) {
      const ordered = [...team.states].sort((a, b) => (a.position < b.position ? -1 : 1));
      for (const s of ordered) if (!seen.has(s.name.toLowerCase())) seen.set(s.name.toLowerCase(), s.name);
    }
    return [...seen.values()].map((name) => ({ id: name, name }));
  },
  { id: 'Done', name: 'Done' },
);

const members = hidden(
  'member_list',
  'Member',
  async (z) => {
    const { members } = await call(z, 'GET', '/members');
    return members.map((m) => ({ id: m.id, name: m.is_agent ? `${m.name} (agent)` : m.name }));
  },
  { id: '0192a3c4-0000-7000-8000-000000000002', name: 'Ada Lovelace' },
);

const labels = hidden(
  'label_list',
  'Label',
  async (z) => {
    const { labels } = await call(z, 'GET', '/labels');
    return labels.map((l) => ({ id: l.id, name: l.name }));
  },
  { id: '0192a3c4-0000-7000-8000-000000000003', name: 'Bug' },
);

const projects = hidden(
  'project_list',
  'Project',
  async (z) => {
    const { projects } = await call(z, 'GET', '/projects');
    return projects.map((p) => ({ id: p.id, name: p.name }));
  },
  { id: '0192a3c4-0000-7000-8000-000000000004', name: 'Launch' },
);

module.exports = { teams, states, members, labels, projects };
