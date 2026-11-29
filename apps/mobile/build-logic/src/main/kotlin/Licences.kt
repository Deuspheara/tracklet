import groovy.json.JsonOutput
import groovy.json.JsonSlurper
import java.io.File
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory
import org.gradle.api.DefaultTask
import org.gradle.api.Project
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.artifacts.result.ResolvedArtifactResult
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.TaskProvider
import org.gradle.maven.MavenModule
import org.gradle.maven.MavenPomArtifact
import org.w3c.dom.Element

/** One library of a build and the licences its Maven description names. */
data class Library(val group: String, val artifact: String, val declared: List<String>)

/** One entry of the list the apps show: what ships, under which terms, and their whole text. */
data class Shipped(val name: String, val parts: List<String>, val licence: String, val text: String)

/** Which text goes with what is shipped (`apps/mobile/licences/README.md`). Pure. */
object Licences {
    /** What a library's builds for one platform add to its name. */
    private val PLATFORM = Regex("-(android|jvm|iosarm64|iossimulatorarm64|uikitarm64|uikitsimarm64)$")

    /** A line this long was broken to fit a page; what follows it belongs to it. */
    private const val WRAPPED = 56

    /** The start of a point in a list, which stays on a line of its own. */
    private val POINT = Regex("""^([*•-] |\(?[0-9a-z]{1,3}[.)] ).*""")

    /** [text] with the lines a page broke joined again, so that a phone can wrap it. No word changes. */
    fun reflowed(text: String): String = text.trim('\n').split(Regex("\n[ \t]*\n")).joinToString("\n\n") { paragraph ->
        val out = StringBuilder()
        var before = 0
        for (line in paragraph.lines().filter { it.isNotBlank() }) {
            val words = line.trim()
            if (out.isNotEmpty()) {
                out.append(if (before >= WRAPPED && !POINT.matches(words)) ' ' else '\n')
            }
            out.append(words)
            before = line.trimEnd().length
        }
        out
    }

    private fun label(declared: String): String = when {
        "apache" in declared.lowercase() -> "Apache 2.0"
        "android software development kit" in declared.lowercase() -> "Android SDK licence"
        else -> declared
    }

    /**
     * The libraries of a build, those of one group and one text together. [read] answers a file
     * of the licence folder, or null. A library without a text is an error that says what to add.
     */
    fun libraries(all: List<Library>, read: (String) -> String?): List<Shipped> {
        val missing = mutableListOf<String>()
        val found = all.mapNotNull { library ->
            val labels = library.declared.map(::label).distinct()
            val own = read("groups/${library.group}.${library.artifact}.txt")
                ?: read("groups/${library.group}.txt")
            // Offered under several, the first we hold the text of is taken.
            val standard = labels.firstNotNullOfOrNull {
                when (it) {
                    "Apache 2.0" -> it to read("Apache-2.0.txt")
                    "Android SDK licence" -> it to read("Android-SDK.txt")
                    else -> null
                }
            }
            val licence = standard?.first ?: labels.joinToString(" or ")
            val text = own ?: standard?.second
            if (text == null) {
                missing += "${library.group}:${library.artifact} (${licence.ifEmpty { "no licence declared" }}): " +
                    "put its licence in apps/mobile/licences/groups/${library.group}.txt"
                null
            } else {
                Triple(library, licence, text)
            }
        }
        require(missing.isEmpty()) { "Libraries without a licence text:\n" + missing.joinToString("\n") }
        return found.groupBy { (library, licence, text) -> Triple(library.group, licence, text) }
            .map { (of, members) ->
                val parts = members.map { it.first.artifact.replace(PLATFORM, "") }
                Shipped(of.first, parts.distinct().sorted(), of.second, of.third)
            }
    }

    /** The lines of `bundled.tsv` that go with these libraries. */
    fun bundled(table: String, all: List<Library>, read: (String) -> String?): List<Shipped> =
        table.lines().filter { it.isNotBlank() && !it.startsWith("#") }.mapNotNull { line ->
            val cells = line.split('\t')
            require(cells.size == 4) { "bundled.tsv: four cells, between tabs, not `$line`" }
            val file = cells[2]
            val with = cells[3]
            val ships = with == "*" || all.any { "${it.group}:${it.artifact}".startsWith(with) }
            val text = requireNotNull(read("bundled/$file")) { "apps/mobile/licences/bundled/$file is missing" }
            Shipped(cells[0], emptyList(), cells[1], text).takeIf { ships }
        }

    /** The notices Google's archives carry: an index of places in one text. */
    fun notices(index: String, text: ByteArray): List<Shipped> {
        val places = JsonSlurper().parseText(index) as Map<*, *>
        return places.map { (name, place) ->
            val at = place as Map<*, *>
            val start = (at["start"] as Number).toInt()
            val words = String(text, start, (at["length"] as Number).toInt(), Charsets.UTF_8)
            Shipped(name.toString(), emptyList(), "Inside Google's libraries", words)
        }
    }

    /** The list as the apps read it: by name, each text written once. */
    fun json(shipped: List<Shipped>): String {
        val sorted = shipped.distinct().sortedWith(compareBy({ it.name.lowercase() }, { it.licence }))
        val texts = sorted.map { reflowed(it.text) }.distinct()
        val libraries = sorted.map {
            mapOf(
                "name" to it.name,
                "parts" to it.parts,
                "licence" to it.licence,
                "text" to texts.indexOf(reflowed(it.text))
            )
        }
        return JsonOutput.toJson(mapOf("libraries" to libraries, "texts" to texts))
    }

    /** What a Maven description says that matters here. */
    fun described(pom: File): Description {
        val root = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(pom).documentElement
        fun Element.children(tag: String): List<Element> = (0 until childNodes.length)
            .mapNotNull { childNodes.item(it) as? Element }.filter { it.tagName == tag }
        fun Element.word(tag: String): String? = children(tag).firstOrNull()?.textContent?.trim()
        return Description(
            licences = root.children("licenses").flatMap { it.children("license") }.mapNotNull { it.word("name") },
            parent = root.children("parent").firstOrNull()?.let {
                "${it.word("groupId")}:${it.word("artifactId")}:${it.word("version")}"
            },
            packaging = root.word("packaging") ?: "jar"
        )
    }
}

/** The licence names of a Maven description, the parent to ask if it names none, and what it packs. */
data class Description(val licences: List<String>, val parent: String?, val packaging: String)

/** Writes `licences.json` for one build. */
abstract class CollectLicences : DefaultTask() {
    /** Each library as `group|artifact|licence;licence`. */
    @get:Input
    abstract val libraries: ListProperty<String>

    /** Google's archives, which carry notices of their own. */
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val archives: ConfigurableFileCollection

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val texts: DirectoryProperty

    @get:OutputDirectory
    abstract val into: DirectoryProperty

    @TaskAction
    fun write() {
        val folder = texts.get().asFile
        val read = { path: String -> File(folder, path).takeIf(File::isFile)?.readText() }
        val all = libraries.get().map { line ->
            val (group, artifact, declared) = line.split('|')
            Library(group, artifact, declared.split(';').filter(String::isNotEmpty))
        }
        val inside = archives.files.flatMap { archive ->
            ZipFile(archive).use { zip ->
                val index = zip.getEntry("third_party_licenses.json")
                val text = zip.getEntry("third_party_licenses.txt")
                if (index == null || text == null) {
                    emptyList()
                } else {
                    Licences.notices(
                        zip.getInputStream(index).reader().readText(),
                        zip.getInputStream(text).readBytes()
                    )
                }
            }
        }
        val table = requireNotNull(read("bundled.tsv")) { "apps/mobile/licences/bundled.tsv is missing" }
        val shipped = Licences.libraries(all, read) + Licences.bundled(table, all, read) + inside
        into.file("licences.json").get().asFile.writeText(Licences.json(shipped))
    }
}

/** The groups whose archives carry notices of their own. */
private val GOOGLE = listOf("com.google.android.gms", "com.google.firebase", "com.google.android.datatransport")

private fun modules(root: ResolvedComponentResult): List<ModuleComponentIdentifier> {
    val seen = mutableSetOf<ResolvedComponentResult>()
    val next = ArrayDeque(listOf(root))
    while (next.isNotEmpty()) {
        val component = next.removeFirst()
        if (!seen.add(component)) continue
        component.dependencies.filterIsInstance<ResolvedDependencyResult>()
            .filterNot { it.isConstraint }
            .forEach { next.add(it.selected) }
    }
    return seen.mapNotNull { it.id as? ModuleComponentIdentifier }
        // A list of versions ships nothing.
        .filterNot { it.module.endsWith("-bom") }
        .sortedBy { it.displayName }
}

private fun Project.fileOf(coordinates: String): File {
    val alone = configurations.detachedConfiguration(dependencies.create(coordinates))
    alone.isTransitive = false
    return alone.singleFile
}

/** The Maven description of `group:artifact:version`, asked for as such: a module has several variants. */
private fun Project.description(coordinates: String): Description {
    val (group, artifact, version) = coordinates.split(':')
    val pom = dependencies.createArtifactResolutionQuery()
        .forModule(group, artifact, version)
        .withArtifacts(MavenModule::class.java, MavenPomArtifact::class.java)
        .execute()
        .resolvedComponents
        .flatMap { it.getArtifacts(MavenPomArtifact::class.java) }
        .filterIsInstance<ResolvedArtifactResult>()
        .single()
    return Licences.described(pom.file)
}

/** What the description of `group:artifact:version` declares, asking its parents if it must. */
private fun Project.licencesOf(coordinates: String, depth: Int = 0): List<String> {
    val (names, parent) = description(coordinates)
    return if (names.isNotEmpty() || parent == null || depth > 4) names else licencesOf(parent, depth + 1)
}

/** A task writing the licences of what `configuration` resolves to. */
fun Project.collectLicences(name: String, configuration: String): TaskProvider<CollectLicences> {
    val shipped = provider { configurations.getByName(configuration) }
        .flatMap { it.incoming.resolutionResult.rootComponent }
        .map(::modules)
    return tasks.register(name, CollectLicences::class.java) {
        libraries.set(
            shipped.map { found ->
                found.map { "${it.group}|${it.module}|${licencesOf(it.displayName).joinToString(";")}" }
            }
        )
        archives.from(
            shipped.map { found ->
                found.filter { it.group in GOOGLE && description(it.displayName).packaging == "aar" }
                    .map { fileOf("${it.displayName}@aar") }
            }
        )
        texts.set(rootProject.layout.projectDirectory.dir("licences"))
        into.set(layout.buildDirectory.dir("licences/$name"))
    }
}
