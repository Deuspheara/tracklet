package app.tavren.tracklet.data

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Vault
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

private const val SWITCH = "crash-reports"
private const val OFF = "off"

/**
 * "Send crash reports": on until the person turns it off. It belongs to the phone, like
 * [Appearance], so signing out or deleting the account keeps it. Offered only by a build that has
 * somewhere to send reports (docs/sentry.md).
 */
class CrashSwitch(private val vault: Vault, info: AppInfo) {
    val offered: Boolean = info.reports != null

    private val chosen = MutableStateFlow(vault.read(SWITCH) != OFF)

    val on: StateFlow<Boolean> = chosen.asStateFlow()

    fun set(on: Boolean) {
        vault.write(SWITCH, if (on) null else OFF)
        chosen.value = on
    }
}
