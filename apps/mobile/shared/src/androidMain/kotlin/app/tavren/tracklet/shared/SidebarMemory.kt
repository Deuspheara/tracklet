/** What the sidebar remembers between launches: which sections and team folders are open, and how wide it is. */
package app.tavren.tracklet.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import app.tavren.tracklet.data.Drafts
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.serializer
import org.koin.compose.koinInject

/** A place to keep a few words under a name; the sidebar's own notes. */
interface SidebarMemory {
    suspend fun recall(key: String): String?

    suspend fun note(key: String, value: String)
}

/** Remembers for as long as the app runs: what a picture or a test gets. */
class ForgetfulSidebarMemory : SidebarMemory {
    private val kept = mutableMapOf<String, String>()

    override suspend fun recall(key: String): String? = kept[key]

    override suspend fun note(key: String, value: String) {
        kept[key] = value
    }
}

/** Kept on the phone with the drafts, per workspace. */
class KeptSidebarMemory(private val drafts: Drafts) : SidebarMemory {
    override suspend fun recall(key: String): String? =
        drafts.read("sidebar:$key", String.serializer())?.takeIf { it.isNotEmpty() }

    override suspend fun note(key: String, value: String) = drafts.keep("sidebar:$key", String.serializer(), value)
}

/** The memory kept on the phone, with the drafts. */
@Composable
fun rememberKeptSidebarMemory(drafts: Drafts = koinInject()): SidebarMemory =
    remember(drafts) { KeptSidebarMemory(drafts) }

val LocalSidebarMemory = compositionLocalOf<SidebarMemory> { ForgetfulSidebarMemory() }

/** A state that starts as `usual`, becomes what was kept under `key`, and keeps what it is set to. */
internal class Remembered<T>(
    private val key: String,
    private val state: MutableState<T>,
    private val memory: SidebarMemory,
    private val scope: CoroutineScope,
    private val write: (T) -> String
) {
    /** Show `next` now, without keeping it yet: while a strip is being dragged. */
    fun preview(next: T) {
        state.value = next
    }

    var value: T
        get() = state.value
        set(next) {
            state.value = next
            scope.launch { memory.note(key, write(next)) }
        }
}

@Composable
internal fun <T> remembered(key: String, usual: T, read: (String) -> T?, write: (T) -> String): Remembered<T> {
    val memory = LocalSidebarMemory.current
    val state = remember(key) { mutableStateOf(usual) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(key, memory) { memory.recall(key)?.let(read)?.let { state.value = it } }
    return remember(key, memory) { Remembered(key, state, memory, scope, write) }
}

@Composable
internal fun rememberedOpen(key: String, usual: Boolean): Remembered<Boolean> =
    remembered("open:$key", usual, { it == "1" }, { if (it) "1" else "0" })

/** The widest and narrowest a person may drag the sidebar to, in points. */
internal const val SIDEBAR_LEAST = 200f
internal const val SIDEBAR_MOST = 400f

internal fun clampSidebar(width: Float): Float = width.coerceIn(SIDEBAR_LEAST, SIDEBAR_MOST)

@Composable
internal fun rememberedWidth(usual: Float): Remembered<Float> =
    remembered("width", usual, { it.toFloatOrNull()?.let(::clampSidebar) }, { it.toString() })
