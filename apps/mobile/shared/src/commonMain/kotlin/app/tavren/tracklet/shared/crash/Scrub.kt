/**
 * The `before_send` rules every Tracklet reporter shares (docs/sentry.md, "What leaves a device"),
 * on an event as Sentry's JSON. The table of cases the Rust and browser filters run proves these
 * too (`crates/telemetry/tests/scrub_cases.json`, read by `ScrubCasesTest`).
 */
package app.tavren.tracklet.shared.crash

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

// The rules of docs/sentry.md ("Masked"), in its order; the Rust filter (crates/telemetry/src/
// errors.rs) and the browser app's (apps/web/src/features/error-reporting/scrub.ts) have the same.
// Each rule sees what the earlier ones left.
private val URL_USERINFO = Regex("""\b([a-z][a-z0-9+.\-]*://)[^\s/@:]+:[^\s/@]*@""", RegexOption.IGNORE_CASE)
private val URL_QUERY = Regex("""\b([a-z][a-z0-9+.\-]*://[^\s?#"'<>]*)[?#][^\s"'<>]*""", RegexOption.IGNORE_CASE)
private val BEARER = Regex("""\b(bearer|basic)\s+\S+""", RegexOption.IGNORE_CASE)
private val SECRET_VALUE = Regex(
    """\b([a-z_\-]*(?:token|secret|password|passwd|pwd|apikey|api_key|key|signature|sig|code|auth|""" +
        """authorization|credential|session|cookie)s?)=[^\s&,;"'<>)]+""",
    RegexOption.IGNORE_CASE
)
private val KNOWN_TOKEN = Regex(
    // Tracklet's own: `tl…_`, agents, personal keys, invitations, sign-in mails, Slack and GitHub
    // connections; then the providers'.
    """\b(?:(?:tl[a-z]*|agt|pat|inv|ml|slk|ghc)_[A-Za-z0-9_\-]{16,}""" +
        """|gh[pousr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,}|glpat-[A-Za-z0-9_\-]{16,}""" +
        """|xox[abeprs]-[A-Za-z0-9\-]{8,}|sntry[su]_[A-Za-z0-9+/=_\-]{16,}|sk-ant-[A-Za-z0-9_\-]{16,}""" +
        """|eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+)"""
)
private val EMAIL = Regex("""[A-Za-z0-9._%+\-]+@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}""")
private val IPV4 = Regex("""\b(?:\d{1,3}\.){3}\d{1,3}\b""")
private val IPV6 = Regex("""\b(?:[0-9A-Fa-f]{1,4}:){3,7}[0-9A-Fa-f]{1,4}\b""")

/** A run of letters, digits and colons: where a shortened address (`::`) is looked for. */
private val COLONS = Regex("""[0-9A-Za-z_:]+""")
private val HEX_WORD = Regex("""[0-9A-Fa-f]*""")
private val HEX_GROUP = Regex("""[0-9A-Fa-f]{1,4}""")
private val PG_DETAIL = Regex("""\(([^()\n]*)\)=\([^()\n]*\)""")
private val DOUBLE_QUOTED = Regex(""""[^"\n]+"""")
private val CURLY_DOUBLE = Regex("“[^”\n]+”")
private val GUILLEMETS = Regex("«[^»\n]+»")

// The closing ’ is also the apostrophe: one followed by a letter (don’t) is inside the text.
private val CURLY_SINGLE = Regex("‘(?:[^’\n]|’[\\p{L}\\p{N}])+’")
private val LONG_RUN = Regex("""[A-Za-z0-9+/=_\-]{32,}""")
private val UUID = Regex("""[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}""")
private val EDGES = Regex("""^[/_\-]+|[/_\-]+$""")
private val DIGIT = Regex("""\d""")

/** The contexts kept: the machine and the program. `rust` is the Rust SDK's name of the runtime. */
private val KEPT_CONTEXTS = setOf("os", "runtime", "rust", "device", "app")

/** What never leaves, whole: about the person, the request, the machine's name, the trail. */
private val REMOVED =
    setOf("request", "user", "extra", "breadcrumbs", "server_name", "modules", "transaction", "culprit")

/** What a stack frame may say beyond where it is: values and the source around it. */
private val FRAME_EXTRAS = setOf("vars", "pre_context", "context_line", "post_context")

/**
 * `run` with a shortened IPv6 address in it masked. One without a digit is left: it reads as a
 * path in code (`Add::add`).
 */
private fun shortenedIpv6(run: String): String {
    if ("::" !in run) return run
    // Words before it (`peer:`), and a colon after it that ends the phrase.
    var from = 0
    var colon = run.indexOf(':')
    while (colon >= 0 && !HEX_WORD.matches(run.substring(from, colon))) {
        from = colon + 1
        colon = run.indexOf(':', from)
    }
    val to = if (run.endsWith(":") && !run.endsWith("::")) run.length - 1 else run.length
    val halves = run.substring(from, to).split("::")
    val groups = halves.flatMap { if (it.isEmpty()) emptyList() else it.split(":") }
    val address = halves.size == 2 &&
        groups.size <= 7 &&
        groups.all { HEX_GROUP.matches(it) } &&
        groups.any { group -> group.any { it.isDigit() } }
    return if (address) "${run.substring(0, from)}[ip]${run.substring(to)}" else run
}

object Scrub {
    /**
     * `text` with URL credentials, queries and fragments, tokens, `name=value` secrets, addresses,
     * Postgres key details, quoted text and long secrets masked. UUIDs stay, as ids; text between
     * backticks stays, as names from the code.
     */
    fun text(text: String): String {
        val masked = text
            .replace(URL_USERINFO, "$1[secret]@")
            .replace(URL_QUERY, "$1?[query]")
            .replace(BEARER, "$1 [token]")
            .replace(SECRET_VALUE, "$1=[token]")
            .replace(KNOWN_TOKEN, "[token]")
            .replace(EMAIL, "[email]")
            .replace(IPV4, "[ip]")
            .replace(COLONS) { shortenedIpv6(it.value) }
            .replace(IPV6, "[ip]")
            .replace(PG_DETAIL, "($1)=([text])")
            .replace(DOUBLE_QUOTED, "\"[text]\"")
            .replace(CURLY_DOUBLE, "“[text]”")
            .replace(GUILLEMETS, "«[text]»")
            .replace(CURLY_SINGLE, "‘[text]’")
        return singleQuoted(masked).replace(LONG_RUN) { longRun(it.value) }
    }

    /** The event with what may not leave removed and its texts masked. Fields not named stay. */
    fun event(event: JsonObject): JsonObject = buildJsonObject {
        for ((key, value) in event) {
            if (key in REMOVED) continue
            val kept = when (key) {
                "message" -> message(value)
                "logentry" -> message(value)
                "tags" -> tags(value)
                "contexts" -> contexts(value)
                "exception" -> exceptions(value)
                "stacktrace" -> stack(value)
                "threads" -> threads(value)
                else -> value
            }
            put(key, kept)
        }
    }

    /** A message as a text, or as Sentry's object: its texts masked, its values that are no text dropped. */
    private fun message(value: JsonElement): JsonElement = when (value) {
        is JsonPrimitive -> masked(value)

        is JsonObject -> JsonObject(
            value.mapNotNull { (key, part) ->
                when (key) {
                    "message", "formatted" -> key to masked(part)
                    "params" -> key to params(part)
                    else -> key to part
                }
            }.toMap()
        )

        else -> value
    }

    private fun params(value: JsonElement): JsonElement = when (value) {
        is JsonArray -> JsonArray(value.filterNot { it is JsonObject || it is JsonArray }.map(::masked))
        else -> value
    }

    private fun tags(value: JsonElement): JsonElement = when (value) {
        is JsonObject -> JsonObject(value.mapValues { (_, tag) -> masked(tag) })
        else -> value
    }

    private fun contexts(value: JsonElement): JsonElement {
        if (value !is JsonObject) return value
        return JsonObject(
            value.filterKeys { it in KEPT_CONTEXTS }.mapValues { (name, context) ->
                if (name == "device" && context is JsonObject) JsonObject(context - "name") else context
            }
        )
    }

    private fun exceptions(value: JsonElement): JsonElement {
        if (value !is JsonObject) return value
        val values = value["values"] as? JsonArray ?: return value
        return JsonObject(
            value + ("values" to JsonArray(values.map { one -> if (one is JsonObject) exception(one) else one }))
        )
    }

    private fun exception(one: JsonObject): JsonObject = JsonObject(
        one.mapValues { (key, part) ->
            when (key) {
                "value" -> masked(part)
                "stacktrace" -> stack(part)
                else -> part
            }
        }
    )

    private fun threads(value: JsonElement): JsonElement {
        if (value !is JsonObject) return value
        val values = value["values"] as? JsonArray ?: return value
        return JsonObject(
            value + (
                "values" to JsonArray(
                    values.map { thread ->
                        if (thread is JsonObject) {
                            JsonObject(
                                thread.mapValues { (key, part) ->
                                    if (key ==
                                        "stacktrace"
                                    ) {
                                        stack(part)
                                    } else {
                                        part
                                    }
                                }
                            )
                        } else {
                            thread
                        }
                    }
                )
                )
        )
    }

    /** Frames keep where they are, never values or the source around them. */
    private fun stack(value: JsonElement): JsonElement {
        if (value !is JsonObject) return value
        val frames = value["frames"] as? JsonArray
        val clean = value - "registers"
        if (frames == null) return JsonObject(clean)
        return JsonObject(
            clean + (
                "frames" to JsonArray(
                    frames.map { frame -> if (frame is JsonObject) JsonObject(frame - FRAME_EXTRAS) else frame }
                )
                )
        )
    }

    private fun masked(value: JsonElement): JsonElement =
        if (value is JsonPrimitive && value.isString) JsonPrimitive(text(value.content)) else value
}

private fun Char?.isWord(): Boolean = this != null && isLetterOrDigit()

/**
 * `'…'` on one line whose quotes do not touch a letter or digit outside: an apostrophe inside a
 * word (can't) is not a quote.
 */
private fun singleQuoted(text: String): String {
    val out = StringBuilder()
    var done = 0
    var open = text.indexOf('\'')
    while (open >= 0) {
        val close = if (text.getOrNull(open - 1).isWord()) -1 else closing(text, open)
        if (close >= 0) {
            out.append(text, done, open).append("'[text]'")
            done = close + 1
        }
        open = text.indexOf('\'', maxOf(open, close) + 1)
    }
    return if (done == 0) text else out.append(text, done, text.length).toString()
}

/** Where the quote opened at `open` closes on its line: a `'` not followed by a letter or digit. */
private fun closing(text: String, open: Int): Int {
    val end = text.indexOf('\n', open + 1)
    val lineEnd = if (end < 0) text.length else end
    var at = text.indexOf('\'', open + 2)
    while (at in 0 until lineEnd && text.getOrNull(at + 1).isWord()) at = text.indexOf('\'', at + 1)
    return if (at in 0 until lineEnd) at else -1
}

/**
 * A run of hex or base64 characters: each piece between UUIDs, less the separators at its ends
 * (`/`, `-`, `_`), is a secret when it is 32 or more characters with a digit (a run without one is
 * a name from the code).
 */
private fun longRun(run: String): String {
    val out = StringBuilder()
    var at = 0
    for (uuid in UUID.findAll(run)) {
        out.append(piece(run.substring(at, uuid.range.first))).append(uuid.value)
        at = uuid.range.last + 1
    }
    return out.append(piece(run.substring(at))).toString()
}

private fun piece(text: String): String {
    val core = text.replace(EDGES, "")
    if (core.length < 32 || !DIGIT.containsMatchIn(core)) return text
    val start = text.length - text.trimStart('/', '_', '-').length
    return text.substring(0, start) + "[secret]" + text.substring(start + core.length)
}

/** `this` less the entries named. */
private operator fun JsonObject.minus(keys: Set<String>): Map<String, JsonElement> = filterKeys { it !in keys }

private operator fun JsonObject.minus(key: String): Map<String, JsonElement> = filterKeys { it != key }
