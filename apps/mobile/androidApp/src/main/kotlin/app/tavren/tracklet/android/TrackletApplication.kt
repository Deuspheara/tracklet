package app.tavren.tracklet.android

import android.app.Application
import android.os.Build
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.CrashReportsBuild
import app.tavren.tracklet.shared.startTracklet
import org.koin.android.ext.koin.androidContext

class TrackletApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        val reports = CrashReportsBuild.of(
            BuildConfig.SENTRY_DSN,
            BuildConfig.SENTRY_RELEASE,
            BuildConfig.SENTRY_ENVIRONMENT
        )
        val info = AppInfo(BuildConfig.VERSION_NAME, deviceName(), reports)
        startTracklet(KeystoreVault(this), info) { androidContext(this@TrackletApplication) }
        Push.start(this)
    }
}

/** "Google Pixel 8": the model, with its maker when the model does not name it. */
private fun deviceName(): String {
    val maker = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }
    return if (Build.MODEL.startsWith(maker, ignoreCase = true)) Build.MODEL else "$maker ${Build.MODEL}"
}
