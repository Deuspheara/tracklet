package app.tavren.tracklet.data

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/** A CSV file the person chose, as words. */
data class PickedCsv(val name: String, val text: String)

/** The way between the import page, which asks for a file, and the app's window, which has the picker. */
class CsvFiles {
    private val asked = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    private val chosen = MutableSharedFlow<PickedCsv>(extraBufferCapacity = 1)

    /** The page wants a file chosen. */
    val asks: SharedFlow<Unit> = asked.asSharedFlow()

    /** Files that were chosen. */
    val picked: SharedFlow<PickedCsv> = chosen.asSharedFlow()

    fun ask() {
        asked.tryEmit(Unit)
    }

    fun deliver(file: PickedCsv) {
        chosen.tryEmit(file)
    }
}
