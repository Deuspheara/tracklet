// What every call to Tracklet goes through: the address, the bearer token and the way an
// error answer is told to the person.

/** The hosted server: the listing serves it only (plan decision C0). Tests aim elsewhere. */
const HOSTED = 'https://tracklet.tavren.app';

const base = () => (process.env.TRACKLET_URL || HOSTED).replace(/\/+$/, '');

/** What the connection asks for. `webhooks` lets the triggers subscribe. */
const SCOPES = 'read write comment webhooks';

/**
 * Calls the public API. `params` are query values and `body` is JSON. An empty value is left
 * out, so a form field left blank means "not given".
 */
async function call(z, method, path, { params, body, allow = [] } = {}) {
  const response = await z.request({
    method,
    url: `${base()}/api/v1${path}`,
    params: clean(params),
    body: body === undefined ? undefined : clean(body),
    // Statuses the caller answers itself (a search that finds nothing).
    skipThrowForStatus: allow.length > 0,
  });
  if (allow.includes(response.status)) return null;
  if (allow.length) response.throwForStatus();
  return response.data;
}

/** The object without what was left empty. */
function clean(values) {
  if (!values) return values;
  const out = {};
  for (const [key, value] of Object.entries(values)) {
    const empty =
      value === undefined || value === null || value === '' || (Array.isArray(value) && !value.length);
    if (!empty) out[key] = value;
  }
  return out;
}

module.exports = { HOSTED, SCOPES, base, call, clean };
