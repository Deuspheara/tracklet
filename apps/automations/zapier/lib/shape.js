// The items Zapier shows: a delivery, or an item of a polling list, as one flat object.

/**
 * `id` tells one change from another (a delivery's id; a polling list makes the same for an
 * update), so a person can pick "the last one"; `<kind>_id` is the issue's, comment's or
 * project's own id. The nested state of an issue is also given as `state_name` and `state_id`,
 * which map into other steps more easily.
 */
function fromDelivery(delivery) {
  const data = delivery.data || {};
  const out = {
    ...data,
    id: delivery.id,
    [`${delivery.event}_id`]: data.id,
    action: delivery.action,
    changed: delivery.changed || [],
    changed_by: delivery.actor_id || null,
    changed_at: delivery.created_at,
  };
  if (data.state && typeof data.state === 'object') {
    out.state_name = data.state.name;
    out.state_id = data.state.id;
  }
  return out;
}

/** An issue, project or comment as an action or a search answers it. */
function plain(kind, data) {
  const out = { ...data, [`${kind}_id`]: data.id };
  if (data.state && typeof data.state === 'object') {
    out.state_name = data.state.name;
    out.state_id = data.state.id;
  }
  return out;
}

module.exports = { fromDelivery, plain };
