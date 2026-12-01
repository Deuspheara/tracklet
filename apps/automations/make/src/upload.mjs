// Writes the app to Make with the Make TypeScript SDK (`@makehq/sdk`): the management side, run
// by the owner of the Make account; not Make runtime code.
//
//   node src/upload.mjs                      a dry run: what would be written, nothing sent
//   node src/upload.mjs --live --audience <a> --connection-type <t> --webhook-type <t> \
//        --type-ids action=<n>,search=<n>,instant=<n>,universal=<n>
//
// Live needs MAKE_API_KEY (scopes sdk-apps:read and sdk-apps:write) and MAKE_ZONE (a host such
// as eu1.make.com) in the environment, never in arguments. The audience, the connection and
// webhook types and the module type ids are the account's to say: they are not guessed. The app is
// created private, confirmed private before anything is written, and every section is read back.
// Nothing is retried, rolled back or published, and no review is asked for.
import { LABEL, NAME, sections } from './app.mjs';

const SAFE = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/;
const ZONE = /^[a-z0-9-]+\.make\.(?:com|celonis\.com)$/;
export const KINDS = ['action', 'search', 'instant', 'universal'];

class Stop extends Error {}

/** What the remote said, without its words (they can echo what was sent). */
function why(error) {
  const status = error && typeof error === 'object' ? error.statusCode : undefined;
  return status
    ? `HTTP ${status}`
    : 'the request failed without a usable answer: look in Make before running again (nothing is retried)';
}

/**
 * Creates the app and writes every component. `client` is the `make.sdk` of the SDK (or a stand-in);
 * `choices` are the account's: audience, connection type, webhook type, module type ids.
 * Answers the steps taken, in order.
 */
export async function createApp(client, choices, all = sections()) {
  const steps = [];
  const done = (name, detail = '') => steps.push({ name, status: 'ok', detail });
  const check = (name, expected, actual) => {
    if (actual !== expected) throw new Stop(`${name}: what Make stored differs from what was sent`);
    done(`${name}.readback`);
  };
  try {
    for (const [key, value] of Object.entries(choices.typeIds)) {
      if (!KINDS.includes(key) || !Number.isInteger(value)) throw new Stop(`bad type id: ${key}`);
    }
    for (const kind of KINDS) {
      if (!(kind in choices.typeIds)) throw new Stop(`say the type id of ${kind} modules (--type-ids)`);
    }
    for (const name of [NAME, ...Object.keys(all.modules), ...Object.keys(all.rpcs), ...Object.keys(all.webhooks)]) {
      if (!SAFE.test(name)) throw new Stop(`not a name Make takes: ${name}`);
    }

    const created = await client.apps.create({
      name: NAME,
      label: LABEL,
      description: 'Issues, comments and projects of Tracklet in your scenarios.',
      private: true,
      audience: choices.audience,
    });
    if (created.name !== NAME) throw new Stop('app.create: Make named the app differently');
    const version = created.version;
    done('app.create', `version ${version}`);
    const full = await client.apps.get(NAME, version, { cols: ['name', 'version', 'public'] });
    if (full.public !== false) throw new Stop('app.private: Make did not confirm the app is private; nothing was written');
    done('app.private');

    await client.apps.setSection(NAME, version, 'base', all.base);
    check('base', all.base, await client.apps.getSection(NAME, version, 'base'));

    // The connection first: what follows binds to it.
    const connection = await client.connections.create(NAME, { type: choices.connectionType, label: LABEL });
    done('connection.create', connection.name);
    for (const [section, body] of Object.entries(all.connection)) {
      await client.connections.setSection(connection.name, section, body);
      check(`connection.${section}`, body, await client.connections.getSection(connection.name, section));
    }

    for (const [name, rpc] of Object.entries(all.rpcs)) {
      await client.rpcs.create(NAME, version, { name, label: rpc.label });
      await client.rpcs.update(NAME, version, name, { connection: connection.name });
      for (const section of ['api', 'parameters']) {
        await client.rpcs.setSection(NAME, version, name, section, rpc[section]);
        check(`rpc.${name}.${section}`, rpc[section], await client.rpcs.getSection(NAME, version, name, section));
      }
      done(`rpc.${name}`);
    }

    // A webhook is named by Make: find what was created by its label.
    for (const [name, hook] of Object.entries(all.webhooks)) {
      await client.webhooks.create(NAME, { type: choices.webhookType, label: hook.label });
      const listed = await client.webhooks.list(NAME);
      const made = listed.filter((w) => w.label === hook.label);
      if (made.length !== 1) throw new Stop(`webhook.${name}: found ${made.length} webhooks labelled ${hook.label}`);
      for (const section of ['api', 'parameters', 'attach', 'detach']) {
        await client.webhooks.setSection(made[0].name, section, hook[section]);
        check(`webhook.${name}.${section}`, hook[section], await client.webhooks.getSection(made[0].name, section));
      }
      hook.remote = made[0].name;
      done(`webhook.${name}`, made[0].name);
    }

    for (const [name, mod] of Object.entries(all.modules)) {
      await client.modules.create(NAME, version, {
        name,
        typeId: choices.typeIds[mod.kind],
        label: mod.label,
        description: mod.description,
        moduleInitMode: 'blank',
      });
      await client.modules.update(NAME, version, name, { connection: connection.name });
      for (const section of ['api', 'parameters', 'expect', 'interface', 'samples']) {
        await client.modules.setSection(NAME, version, name, section, mod[section]);
        check(`module.${name}.${section}`, mod[section], await client.modules.getSection(NAME, version, name, section));
      }
      done(`module.${name}`);
    }
  } catch (error) {
    steps.push({ name: 'stopped', status: 'failed', detail: error instanceof Stop ? error.message : why(error) });
    return { ok: false, steps };
  }
  return { ok: true, steps };
}

/** An in-memory stand-in: stores what it is sent and gives it back, for a dry run and the tests. */
export function mockClient() {
  const store = new Map();
  const names = new Map();
  const key = (...parts) => parts.join('/');
  const section = (prefix) => ({
    setSection: async (...args) => {
      const body = args.pop();
      store.set(key(prefix, ...args), body);
    },
    getSection: async (...args) => store.get(key(prefix, ...args)),
  });
  const modules = new Map();
  return {
    store,
    apps: {
      create: async (body) => ({ name: body.name, version: 1, public: false }),
      get: async (name, version) => ({ name, version, public: false }),
      setSection: async (n, v, s, body) => void store.set(key('app', n, v, s), body),
      getSection: async (n, v, s) => store.get(key('app', n, v, s)),
    },
    connections: {
      create: async (app) => ({ name: `${app}1`, label: 'x', type: 'oauth' }),
      ...(() => {
        const s = section('connection');
        return s;
      })(),
    },
    rpcs: {
      create: async () => ({}),
      update: async () => ({}),
      ...section('rpc'),
    },
    webhooks: {
      create: async (app, body) => {
        names.set(body.label, `${app}-${names.size + 1}`);
      },
      list: async () => [...names].map(([label, name]) => ({ label, name })),
      ...section('webhook'),
    },
    modules: {
      create: async (app, v, body) => void modules.set(body.name, body),
      update: async () => ({}),
      ...section('module'),
    },
  };
}

function parse(argv) {
  const out = { live: false, typeIds: {} };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--live') out.live = true;
    else if (a === '--audience') out.audience = argv[++i];
    else if (a === '--connection-type') out.connectionType = argv[++i];
    else if (a === '--webhook-type') out.webhookType = argv[++i];
    else if (a === '--type-ids') {
      for (const pair of String(argv[++i] ?? '').split(',')) {
        const [k, v] = pair.split('=');
        out.typeIds[k] = Number(v);
      }
    } else throw new Error(`unknown argument: ${a}`);
  }
  return out;
}

async function main() {
  const args = parse(process.argv.slice(2));
  const report = (r, mode) => {
    console.log(`Mode: ${mode}`);
    for (const s of r.steps) console.log(`  ${s.name.padEnd(40)} ${s.status}${s.detail ? ` ${s.detail}` : ''}`);
    console.log(r.ok ? 'Result: all steps passed.' : 'Result: FAILED. Nothing is rolled back; look in Make before running again.');
  };
  if (!args.live) {
    const dry = await createApp(mockClient(), { audience: 'dry-run', connectionType: 'oauth', webhookType: 'web', typeIds: { action: 4, search: 9, instant: 10, universal: 12 } });
    report(dry, 'dry run (an in-memory stand-in; nothing was sent to Make)');
    process.exit(dry.ok ? 0 : 1);
  }
  const { MAKE_API_KEY: key, MAKE_ZONE: zone } = process.env;
  if (!key || !zone || !ZONE.test(zone)) throw new Error('set MAKE_API_KEY and MAKE_ZONE (a host such as eu1.make.com)');
  for (const need of ['audience', 'connectionType', 'webhookType']) {
    if (!args[need]) throw new Error(`say --${need.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`);
  }
  const { Make } = await import('@makehq/sdk');
  const make = new Make(key, zone);
  const result = await createApp(make.sdk, args);
  report(result, 'live');
  console.log('Next, by hand in Make: set the connection\'s common data (client id and secret), bind each');
  console.log('webhook to the connection and each Watch module to its webhook, add the icon, then test.');
  process.exit(result.ok ? 0 : 1);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main().catch((e) => {
    console.error(String(e.message ?? e));
    process.exit(1);
  });
}
