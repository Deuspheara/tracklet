package app.tavren.tracklet.model

/**
 * The languages the device asks for, the preferred one first, as codes such as `fr`: what the app
 * speaks in, and what the server is told to write its mails in.
 */
expect fun deviceLanguages(): List<String>
