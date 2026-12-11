package app.tavren.tracklet.designsystem

import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords
import io.github.vinceglb.filekit.PlatformFile
import io.github.vinceglb.filekit.delete
import io.github.vinceglb.filekit.dialogs.FileKitType
import io.github.vinceglb.filekit.dialogs.compose.rememberCameraPickerLauncher
import io.github.vinceglb.filekit.dialogs.compose.rememberFilePickerLauncher
import io.github.vinceglb.filekit.name
import io.github.vinceglb.filekit.readBytes
import kotlinx.coroutines.launch

/**
 * Where a file to attach comes from: the camera, the photos or the files, each by the system's own
 * screen. `onFile` gets its name and what it holds; a choice given up gives nothing.
 */
@Composable
fun AttachCard(onFile: (name: String, bytes: ByteArray) -> Unit, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    fun take(file: PlatformFile?, name: String? = null, passing: Boolean = false) {
        if (file == null) return
        // Read before the card goes: its scope goes with it.
        scope.launch {
            val held = file.readBytes()
            if (passing) file.delete(mustExist = false)
            onFile(name ?: file.name, held)
            onClose()
        }
    }
    // The camera's own file name says nothing to anyone. The picture it writes is the app's own
    // copy, which does not stay once read.
    val camera = rememberCameraPickerLauncher { take(it, "Photo.jpg", passing = true) }
    val photos = rememberFilePickerLauncher(type = FileKitType.Image) { take(it) }
    val files = rememberFilePickerLauncher { take(it) }
    PickerCard(SharedWords.attachTitle, onClose) {
        item(key = "camera") {
            PickerRow(SharedWords.attachTakePhoto, false, { camera.launch() }, { RowGlyph(TrackletIcons.Camera) })
        }
        item(key = "photo") {
            PickerRow(SharedWords.attachChoosePhoto, false, { photos.launch() }, { RowGlyph(TrackletIcons.Image) })
        }
        item(key = "file") {
            PickerRow(SharedWords.attachChooseFile, false, { files.launch() }, { RowGlyph(TrackletIcons.Paperclip) })
        }
    }
}
