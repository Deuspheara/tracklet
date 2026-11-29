package app.tavren.tracklet.designsystem

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext

/** Puts text on the system's clipboard. */
@Composable
fun rememberCopy(): (String) -> Unit {
    val context = LocalContext.current
    return remember(context) {
        { words ->
            val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            clipboard.setPrimaryClip(ClipData.newPlainText("Tracklet", words))
        }
    }
}
