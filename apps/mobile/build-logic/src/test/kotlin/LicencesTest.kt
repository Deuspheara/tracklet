import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class LicencesTest {
    private val folder = mapOf(
        "Apache-2.0.txt" to "apache words",
        "Android-SDK.txt" to "sdk words",
        "groups/org.mit.txt" to "MIT, Ada",
        "bundled/icons.txt" to "icon words",
        "bundled/db.txt" to "db words"
    )

    private fun library(group: String, artifact: String, vararg declared: String) =
        Library(group, artifact, declared.toList())

    @Test
    fun aGroupUnderOneLicenceIsOneEntryWithItsWholeText() {
        val all = listOf(
            library("io.x", "core", "The Apache Software License, Version 2.0"),
            library("io.x", "client", "Apache-2.0"),
            library("com.g", "play", "Android Software Development Kit License"),
            library("org.mit", "tool", "MIT License")
        )
        val shipped = Licences.libraries(all, folder::get)
        assertEquals(
            listOf(
                Shipped("io.x", listOf("client", "core"), "Apache 2.0", "apache words"),
                Shipped("com.g", listOf("play"), "Android SDK licence", "sdk words"),
                Shipped("org.mit", listOf("tool"), "MIT License", "MIT, Ada")
            ),
            shipped
        )
    }

    @Test
    fun aLicenceThatNamesItsHolderMustBeThere() {
        val refused = assertFailsWith<IllegalArgumentException> {
            Licences.libraries(listOf(library("org.new", "thing", "MIT"), library("org.quiet", "one")), folder::get)
        }
        assertTrue("groups/org.new.txt" in refused.message.orEmpty(), refused.message)
        assertTrue("no licence declared" in refused.message.orEmpty(), refused.message)
    }

    @Test
    fun whatComesWithALibraryIsListedWithIt() {
        val table = "# comment\nIcons\tISC\ticons.txt\t*\nDatabase\tPublic domain\tdb.txt\tio.x:sqlite"
        assertEquals(listOf("Icons"), Licences.bundled(table, emptyList(), folder::get).map { it.name })
        val with = listOf(library("io.x", "sqlite-bundled", "Apache-2.0"))
        assertEquals(listOf("Icons", "Database"), Licences.bundled(table, with, folder::get).map { it.name })
    }

    @Test
    fun noticesAreCutFromTheirTextAndEachTextIsWrittenOnce() {
        val found = Licences.notices(
            """{"one":{"start":0,"length":5},"two":{"start":5,"length":5}}""",
            "firstfirst".toByteArray()
        )
        assertEquals(listOf("first", "first"), found.map { it.text })
        val json = Licences.json(found)
        assertEquals(1, Regex("first").findAll(json).count(), json)
    }

    @Test
    fun brokenLinesAreJoinedAndPointsAreNot() {
        val page = """
            |   Redistribution and use in source and binary forms, with or without
            |modification, are permitted provided that:
            |
            |   (a) You must give any other recipients of the Work or Derivative Works
            |       a copy of this License; and
            |   * keep this notice, which is long enough to have been broken by a page
            |   * and this one.
        """.trimMargin()
        assertEquals(
            "Redistribution and use in source and binary forms, with or without modification, are permitted " +
                "provided that:\n\n(a) You must give any other recipients of the Work or Derivative Works a copy " +
                "of this License; and\n* keep this notice, which is long enough to have been broken by a page\n" +
                "* and this one.",
            Licences.reflowed(page)
        )
    }

    @Test
    fun theBuildsOfOneLibraryForSeveralPlatformsAreOnePart() {
        val all = listOf(library("io.x", "core", "Apache-2.0"), library("io.x", "core-iosarm64", "Apache-2.0"))
        assertEquals(listOf("core"), Licences.libraries(all, folder::get).single().parts)
    }

    @Test
    fun aDescriptionNamesItsLicenceOrItsParent() {
        val pom = File.createTempFile("pom", ".xml")
        pom.writeText(
            "<project><parent><groupId>g</groupId><artifactId>p</artifactId><version>1</version></parent>" +
                "<dependencies><dependency><name>not a licence</name></dependency></dependencies></project>"
        )
        assertEquals(Description(emptyList(), "g:p:1", "jar"), Licences.described(pom))
        pom.writeText(
            "<project><packaging>aar</packaging><licenses><license><name> MIT </name></license></licenses></project>"
        )
        assertEquals(Description(listOf("MIT"), null, "aar"), Licences.described(pom))
        pom.delete()
    }
}
