const zapier = require('zapier-platform-core');
const App = require('../index');
const kit = require('../../testkit');

const tester = zapier.createAppTester(App);

/** A bundle that signs in with a key, as a connected account would with its access token. */
const bundle = (ws, inputData = {}, extra = {}) => ({
  authData: { access_token: ws.key },
  inputData,
  ...extra,
});

module.exports = { App, tester, bundle, kit };
