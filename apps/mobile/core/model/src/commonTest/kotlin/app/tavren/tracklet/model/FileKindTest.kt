package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class FileKindTest {
    @Test
    fun theNameWinsOverAWrongType() {
        assertEquals(FileKind.Code, fileKind("a.TS", "video/mp2t"))
        assertEquals(FileKind.Sheet, fileKind("a.csv", "application/vnd.ms-excel"))
        assertEquals(FileKind.Archive, fileKind("noext", "application/zip"))
        assertEquals(FileKind.Audio, fileKind("a.bin", "audio/x-thing"))
        assertEquals(FileKind.Unknown, fileKind("a", "application/octet-stream"))
    }

    @Test
    fun onlyDrawablePicturesHaveAThumbnail() {
        assertTrue(hasThumbnail("Image/PNG; x=1"))
        assertFalse(hasThumbnail("image/svg+xml"))
    }
}
