package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.model.Vault

/** Events of one kind per window. The server's and the Mac app's throttle has the same numbers. */
const val PER_KIND = 10

/** Events of all kinds per window. */
const val PER_PROCESS = 60

/** The throttle's window: an hour. */
const val WINDOW_MILLIS = 3_600_000L

/** Kinds remembered at once; a new kind past this is dropped until a window ends. */
private const val MAX_KINDS = 256

/** Reports one phone sends in a day, whatever it restarts: a crash at launch repeats each launch. */
const val PER_DAY = 30

private const val DAY_MILLIS = 86_400_000L
private const val SENT_TODAY = "crash-reports-sent"

/**
 * At most [PER_KIND] events of one kind and [PER_PROCESS] in all per [WINDOW_MILLIS], counted in
 * fixed windows from each kind's first event. As `Throttle` in crates/telemetry/src/errors.rs.
 */
class Throttle {
    private val kinds = mutableMapOf<String, Window>()
    private var all: Window? = null

    private class Window(val start: Long, var count: Int = 0)

    /** Whether an event of `kind` may be sent at `now`; counts it when it may. */
    fun allow(kind: String, now: Long): Boolean {
        fun fresh(window: Window) = now - window.start >= WINDOW_MILLIS
        val total = all?.takeUnless(::fresh) ?: Window(now).also { all = it }
        if (kind !in kinds && kinds.size >= MAX_KINDS) {
            kinds.values.removeAll(::fresh)
            if (kinds.size >= MAX_KINDS) return false
        }
        val one = kinds[kind]?.takeUnless(::fresh) ?: Window(now).also { kinds[kind] = it }
        if (one.count >= PER_KIND || total.count >= PER_PROCESS) return false
        one.count++
        total.count++
        return true
    }
}

/**
 * At most [PER_DAY] reports a day from this phone, counted in the vault so that a crash at each
 * launch stops being sent. Days are UTC days.
 */
class DailyCap(private val vault: Vault) {
    /** Whether one more report may leave at `now`; counts it when it may. */
    fun allow(now: Long): Boolean {
        val today = now / DAY_MILLIS
        val (day, sent) = vault.read(SENT_TODAY)?.split(':')?.mapNotNull(String::toLongOrNull)
            ?.takeIf { it.size == 2 }
            ?.let { it[0] to it[1] }
            ?: (today to 0L)
        val count = if (day == today) sent else 0L
        if (count >= PER_DAY) return false
        vault.write(SENT_TODAY, "$today:${count + 1}")
        return true
    }
}
