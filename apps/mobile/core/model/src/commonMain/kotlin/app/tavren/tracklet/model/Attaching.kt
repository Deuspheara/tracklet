package app.tavren.tracklet.model

/** A file to be attached to an issue. */
data class NewAttachment(
    val id: String,
    val issueId: String,
    val filename: String,
    val contentType: String,
    val size: Long
)

/** The largest file the server takes. */
const val ATTACHMENT_BYTES_MAX = 25 * 1024 * 1024

private val kinds = mapOf(
    "png" to "image/png",
    "jpg" to "image/jpeg",
    "jpeg" to "image/jpeg",
    "gif" to "image/gif",
    "webp" to "image/webp",
    "heic" to "image/heic",
    "pdf" to "application/pdf",
    "txt" to "text/plain",
    "log" to "text/plain",
    "md" to "text/markdown",
    "csv" to "text/csv",
    "json" to "application/json",
    "zip" to "application/zip",
    "gz" to "application/gzip",
    "doc" to "application/msword",
    "docx" to "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "xls" to "application/vnd.ms-excel",
    "xlsx" to "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "pptx" to "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "mp4" to "video/mp4",
    "mov" to "video/quicktime",
    "webm" to "video/webm"
)

/** Why a file is not taken; the screens say these in the system's language. */
const val ATTACHMENT_REFUSED_KIND = "This kind of file cannot be attached."
const val ATTACHMENT_REFUSED_EMPTY = "Empty files cannot be attached."
const val ATTACHMENT_REFUSED_SIZE = "Attachments are limited to 25 MB."

/** The kind of content a file of this name holds, or null when the server takes none such. */
fun contentTypeFor(filename: String): String? = kinds[filename.substringAfterLast('.', "").lowercase()]
