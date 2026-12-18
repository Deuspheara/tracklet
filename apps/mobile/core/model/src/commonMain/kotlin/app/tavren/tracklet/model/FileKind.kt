/** What a file is, for its preview: a thumbnail for a picture, an icon for the rest. */
package app.tavren.tracklet.model

/** The same table as `apps/web/src/features/files/kind.ts`: change them together. */
enum class FileKind(internal val endings: String) {
    Image("png jpg jpeg gif webp heic heif svg bmp tif tiff avif"),
    Video("mp4 mov webm m4v mkv avi"),
    Audio("mp3 wav m4a aac ogg flac"),
    Pdf("pdf"),
    Sheet("csv tsv xls xlsx ods numbers"),
    Code("json js jsx mjs cjs ts tsx rs py rb go java kt swift c h cpp hpp cs php sh sql html css xml yml yaml toml"),
    Archive("zip gz tgz tar bz2 xz 7z rar"),
    Text("txt md log rtf doc docx odt pages ppt pptx odp key"),
    Unknown("")
}

/** The pictures a phone draws itself. */
private val drawn = setOf("image/png", "image/jpeg", "image/gif", "image/webp", "image/heic", "image/heif")

private val byType = mapOf(
    "application/pdf" to FileKind.Pdf,
    "application/vnd.ms-excel" to FileKind.Sheet,
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" to FileKind.Sheet,
    "text/csv" to FileKind.Sheet,
    "application/json" to FileKind.Code,
    "application/zip" to FileKind.Archive,
    "application/gzip" to FileKind.Archive,
    "application/msword" to FileKind.Text,
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document" to FileKind.Text,
    "application/vnd.openxmlformats-officedocument.presentationml.presentation" to FileKind.Text
)

private fun base(contentType: String) = contentType.substringBefore(';').trim().lowercase()

/** Whether a file of this type is shown as a small picture of itself. */
fun hasThumbnail(contentType: String): Boolean = base(contentType) in drawn

/** A drawable picture is decided by its type; then the name wins over the type, which is often wrong. */
fun fileKind(filename: String, contentType: String): FileKind {
    val type = base(contentType)
    if (type in drawn) return FileKind.Image
    val ending = filename.substringAfterLast('.', "").lowercase()
    val named = FileKind.entries.firstOrNull { ending.isNotEmpty() && ending in it.endings.split(' ') }
    return named ?: byType[type] ?: when (type.substringBefore('/')) {
        "image" -> FileKind.Image
        "video" -> FileKind.Video
        "audio" -> FileKind.Audio
        "text" -> FileKind.Text
        else -> FileKind.Unknown
    }
}
