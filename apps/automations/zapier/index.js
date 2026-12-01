// Tracklet for Zapier (plan: docs/ADR 0029). Thin: every call is the public API, signed in
// with OAuth; the listing serves the hosted server only.
const authentication = require('./authentication');
const events = require('./triggers/events');
const lists = require('./triggers/lists');
const issues = require('./creates/issues');
const projects = require('./creates/projects');
const searches = require('./searches');
const { version } = require('./package.json');
// Zapier reads this to know which platform the app was built for.
const platformVersion = require('zapier-platform-core').version;

const addToken = (request, z, bundle) => {
  request.headers = request.headers || {};
  if (bundle.authData && bundle.authData.access_token) {
    request.headers.Authorization = `Bearer ${bundle.authData.access_token}`;
  }
  request.headers.Accept = 'application/json';
  return request;
};

/** An answer that is not a success: Tracklet says why in `error`; say it as it is. */
const tellErrors = (response, z) => {
  if (response.status >= 400 && !response.request.skipThrowForStatus) {
    const why = (response.data && response.data.error) || `Tracklet answered ${response.status}`;
    // A refused request is the person's to fix; a server error is Tracklet's.
    if (response.status < 500 && response.status !== 401 && response.status !== 429) {
      throw new z.errors.HaltedError(why);
    }
    throw new z.errors.Error(why, 'TrackletError', response.status);
  }
  return response;
};

module.exports = {
  version,
  platformVersion,
  authentication,
  beforeRequest: [addToken],
  afterResponse: [tellErrors],
  triggers: {
    [events.newIssue.key]: events.newIssue,
    [events.updatedIssue.key]: events.updatedIssue,
    [events.newComment.key]: events.newComment,
    [events.newProject.key]: events.newProject,
    [events.updatedProject.key]: events.updatedProject,
    [lists.teams.key]: lists.teams,
    [lists.states.key]: lists.states,
    [lists.members.key]: lists.members,
    [lists.labels.key]: lists.labels,
    [lists.projects.key]: lists.projects,
  },
  creates: {
    [issues.create.key]: issues.create,
    [issues.update.key]: issues.update,
    [issues.changeState.key]: issues.changeState,
    [issues.comment.key]: issues.comment,
    [projects.create.key]: projects.create,
    [projects.update.key]: projects.update,
  },
  searches: {
    [searches.issue.key]: searches.issue,
    [searches.project.key]: searches.project,
  },
  searchOrCreates: {
    [searches.findOrCreateIssue.key]: searches.findOrCreateIssue,
    [searches.findOrCreateProject.key]: searches.findOrCreateProject,
  },
  flags: { cleanInputData: true },
};
