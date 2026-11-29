package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals

class LicencesTest {
    @Test
    fun theListABuildWritesIsRead() {
        val read = ShippedLicences.read(
            """{"libraries":[{"name":"io.x","parts":["core"],"licence":"Apache 2.0","text":1},
                {"name":"Icons","parts":[],"licence":"ISC","text":0}],"texts":["icon words","apache words"]}"""
        )
        assertEquals(listOf("io.x", "Icons"), read.libraries.map { it.name })
        assertEquals("apache words", read.textOf(read.libraries.first()))
        assertEquals("", read.textOf(ShippedLibrary("none", licence = "?", text = 9)))
    }
}
