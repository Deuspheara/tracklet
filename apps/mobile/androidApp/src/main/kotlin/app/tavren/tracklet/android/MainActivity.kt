package app.tavren.tracklet.android

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.KeyboardShortcutGroup
import android.view.Menu
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.lifecycle.lifecycleScope
import app.tavren.tracklet.designsystem.shortcutGroups
import app.tavren.tracklet.shared.TrackletRoot
import app.tavren.tracklet.shared.appInFront
import app.tavren.tracklet.shared.appIsDark
import app.tavren.tracklet.shared.csvAsks
import app.tavren.tracklet.shared.csvPicked
import app.tavren.tracklet.shared.isPageLink
import app.tavren.tracklet.shared.openLink
import app.tavren.tracklet.shared.pushAsks
import app.tavren.tracklet.shared.receiveShared
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    // The import page's file: a CSV from the device's documents, read as words and handed to the page.
    private val csvPicker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@registerForActivityResult
        lifecycleScope.launch {
            val read = withContext(Dispatchers.IO) {
                runCatching {
                    val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                        ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file.csv"
                    val text = contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() }
                    if (text == null) null else name to text
                }.getOrNull()
            }
            read?.let { (name, text) -> csvPicked(name, text) }
        }
    }

    private val notificationPrompt =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { Push.look(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        // A recreated activity, or one reopened from the recents, was already given its link.
        if (savedInstanceState == null) follow(intent)
        lifecycleScope.launch {
            csvAsks().collect {
                csvPicker.launch(arrayOf("text/csv", "text/comma-separated-values", "text/plain", "*/*"))
            }
        }
        lifecycleScope.launch {
            pushAsks().collect {
                // The prompt is only called for where the system has one, from Android 13.
                Push.ask(this@MainActivity) { notificationPrompt.launch(Manifest.permission.POST_NOTIFICATIONS) }
            }
        }
        setContent {
            SystemBars(dark = appIsDark())
            TrackletRoot(BuildConfig.DEFAULT_SERVER, onOpenMail = ::openMail) { MainShell() }
        }
    }

    /** The system's bars take the app's look, which may not be the system's. */
    @Composable
    private fun SystemBars(dark: Boolean) {
        DisposableEffect(dark) {
            val clear = Color.TRANSPARENT
            enableEdgeToEdge(
                statusBarStyle = SystemBarStyle.auto(clear, clear) { dark },
                navigationBarStyle = SystemBarStyle.auto(clear, clear) { dark }
            )
            onDispose {}
        }
    }

    override fun onStart() {
        super.onStart()
        appInFront(true)
        Push.look(this)
    }

    override fun onStop() {
        // Turning the phone stops and starts the activity; the app never left.
        if (!isChangingConfigurations) appInFront(false)
        super.onStop()
    }

    /** Meta+/ lists the keys of the shared registry the screens answer. */
    override fun onProvideKeyboardShortcuts(data: MutableList<KeyboardShortcutGroup>, menu: Menu?, deviceId: Int) {
        super.onProvideKeyboardShortcuts(data, menu, deviceId)
        data.addAll(shortcutGroups())
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    private fun follow(intent: Intent) {
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        if (intent.action == Intent.ACTION_VIEW) intent.dataString?.let(::openLink)
        // A notification pressed starts the app with the address it was sent with. Any app can
        // start this one with such words, so only a page is taken from them.
        intent.getStringExtra("url")?.takeIf(::isPageLink)?.let(::openLink)
        if (intent.isShare) {
            lifecycleScope.launch {
                receiveShared(withContext(Dispatchers.IO) { sharedBy(intent, contentResolver, packageName) })
            }
        }
    }

    private fun openMail() {
        val mail = Intent.makeMainSelectorActivity(Intent.ACTION_MAIN, Intent.CATEGORY_APP_EMAIL)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            startActivity(mail)
        } catch (_: ActivityNotFoundException) {
            // A phone without a mail app reads its mail elsewhere.
        }
    }
}
