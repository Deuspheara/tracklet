package app.tavren.tracklet.model

/** What the server asks of a restore key: `options` to hand to the phone, `id` to send back. */
data class RestoreQuestion(val id: String, val options: String)
