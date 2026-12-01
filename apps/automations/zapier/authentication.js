// Sign-in: Tracklet's OAuth 2.1 with PKCE (the server requires S256 from every client, ours
// included) and rotating refresh tokens. One connection is one person in one workspace, chosen
// on the consent screen, so no call names a workspace.
const { HOSTED, SCOPES, base } = require('./lib/api');

module.exports = {
  type: 'oauth2',
  oauth2Config: {
    authorizeUrl: {
      url: `${HOSTED}/oauth/authorize`,
      params: {
        client_id: '{{process.env.CLIENT_ID}}',
        state: '{{bundle.inputData.state}}',
        redirect_uri: '{{bundle.inputData.redirect_uri}}',
        response_type: 'code',
        scope: SCOPES,
      },
    },
    getAccessToken: {
      url: `${HOSTED}/oauth/token`,
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: {
        code: '{{bundle.inputData.code}}',
        client_id: '{{process.env.CLIENT_ID}}',
        client_secret: '{{process.env.CLIENT_SECRET}}',
        redirect_uri: '{{bundle.inputData.redirect_uri}}',
        grant_type: 'authorization_code',
        code_verifier: '{{bundle.inputData.code_verifier}}',
      },
    },
    refreshAccessToken: {
      url: `${HOSTED}/oauth/token`,
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: {
        refresh_token: '{{bundle.authData.refresh_token}}',
        client_id: '{{process.env.CLIENT_ID}}',
        client_secret: '{{process.env.CLIENT_SECRET}}',
        grant_type: 'refresh_token',
      },
    },
    enablePkce: true,
    autoRefresh: true,
    scope: SCOPES,
  },
  // Also what Zapier calls to see that the connection still works.
  test: async (z) => {
    const response = await z.request({ url: `${base()}/api/v1/me` });
    return response.data;
  },
  // "Acme · Ada Lovelace": the workspace and the person it acts as.
  connectionLabel: (z, bundle) => {
    const me = bundle.inputData || {};
    const workspace = me.workspaces && me.workspaces[0] && me.workspaces[0].name;
    return [workspace, me.user && me.user.name].filter(Boolean).join(' · ') || 'Tracklet';
  },
};
