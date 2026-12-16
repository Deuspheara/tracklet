package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.CycleEdit
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.NewAttachment
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.ViewDraft
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.StructureKind
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/** The server's description of its API, `apps/web/openapi.json`, as far as the app depends on it. */
private object Description {
    private val document = Json.parseToJsonElement(
        File(checkNotNull(System.getProperty("tracklet.openapi"))).readText()
    ).jsonObject

    class Operation(val name: String, val body: JsonObject)

    fun operation(method: String, path: String): Operation? = document.getValue("paths").jsonObject
        .entries
        .firstOrNull { (template, item) ->
            method in item.jsonObject && Regex(template.replace(Regex("\\{[^}]+\\}"), "[^/]+")).matches(path)
        }
        ?.let { (template, item) ->
            Operation("${method.uppercase()} $template", item.jsonObject.getValue(method).jsonObject)
        }

    fun queryParameters(operation: Operation): Set<String> = operation.body["parameters"]?.jsonArray.orEmpty()
        .map { it.jsonObject }
        .filter { it.text("in") == "query" }
        .map { it.text("name")!! }
        .toSet()

    fun content(holder: JsonElement?): JsonObject? = holder?.jsonObject
        ?.get("content")?.jsonObject
        ?.get("application/json")?.jsonObject
        ?.get("schema")?.jsonObject

    /** The schema meant, and whether it may be null. */
    fun resolve(schema: JsonObject): Pair<JsonObject, Boolean> {
        val variants = schema["oneOf"]?.jsonArray?.map { it.jsonObject }.orEmpty()
        val others = variants.filter { it.text("type") != "null" }
        val parts = schema["allOf"]?.jsonArray
        return when {
            schema.text("\$ref") != null -> resolve(component(schema.text("\$ref")!!.substringAfterLast('/')))
            others.size == 1 -> resolve(others.single()).first to (others.size < variants.size)
            parts != null -> merged(parts.map { resolve(it.jsonObject).first }) to false
            else -> withoutNull(schema)
        }
    }

    private fun component(name: String) =
        document.getValue("components").jsonObject.getValue("schemas").jsonObject.getValue(name).jsonObject

    /** A part that is one of several shapes (`oneOf`) adds all their properties, none of them required. */
    private fun merged(parts: List<JsonObject>): JsonObject {
        val plain = parts.filter { "oneOf" !in it }
        val either = parts.filter { "oneOf" in it }
            .flatMap { part -> part.getValue("oneOf").jsonArray.map { resolve(it.jsonObject).first } }
        return JsonObject(
            mapOf(
                "type" to JsonPrimitive("object"),
                "properties" to
                    JsonObject((plain + either).flatMap { it.properties().entries }.associate { it.toPair() }),
                "required" to JsonArray(plain.flatMap { it.required() }.map { JsonPrimitive(it) })
            )
        )
    }

    /** `["string", "null"]` read as a string that may be null. */
    private fun withoutNull(schema: JsonObject): Pair<JsonObject, Boolean> {
        val types = schema["type"] as? JsonArray ?: return schema to false
        val named = types.map { it.jsonPrimitive.content }
        val plain = JsonObject(schema + ("type" to JsonPrimitive(named.single { it != "null" })))
        return plain to ("null" in named)
    }

    fun schema(name: String) = component(name)

    fun values(name: String): List<String> = component(name).getValue("enum").jsonArray.map { it.jsonPrimitive.content }
}

private fun JsonObject.text(key: String): String? = (this[key] as? JsonPrimitive)?.content

private fun JsonObject.properties(): JsonObject = this["properties"]?.jsonObject ?: JsonObject(emptyMap())

private fun JsonObject.required(): List<String> = this["required"]?.jsonArray?.map {
    it.jsonPrimitive.content
}.orEmpty()

/** An answer the description allows: everything there is, or the least that may be sent. */
private fun sample(schema: JsonObject, least: Boolean, depth: Int = 0): JsonElement {
    val (meant, nullable) = Description.resolve(schema)
    if (nullable && (least || depth > 4)) return JsonNull
    meant["enum"]?.jsonArray?.let { return it.first() }
    return when (meant.text("type")) {
        "string" -> JsonPrimitive("text")

        "integer" -> JsonPrimitive(1)

        "number" -> JsonPrimitive(1.5)

        "boolean" -> JsonPrimitive(true)

        "array" -> JsonArray(
            if (depth > 4) emptyList() else listOf(sample(meant.getValue("items").jsonObject, least, depth + 1))
        )

        else -> JsonObject(
            meant.properties()
                .filterKeys { !least || it in meant.required() }
                .mapValues { sample(it.value.jsonObject, least, depth + 1) }
        )
    }
}

/** What in `value` the description would not accept. */
private fun refused(value: JsonElement, schema: JsonObject, at: String): List<String> {
    val (meant, nullable) = Description.resolve(schema)
    val shapes = meant["oneOf"]?.jsonArray?.map { Description.resolve(it.jsonObject).first }
    return when {
        value is JsonNull -> if (nullable) emptyList() else listOf("$at may not be null")

        shapes != null -> refusedByShapes(value, shapes, at)

        "enum" in meant ->
            if (value in meant.getValue("enum").jsonArray) emptyList() else listOf("$at cannot be $value")

        !fits(value, meant.text("type")) -> listOf("$at is not a ${meant.text("type")}")

        value is JsonArray -> value.flatMap { refused(it, meant.getValue("items").jsonObject, "$at[]") }

        // An object the description leaves open, such as the fields of a row, takes anything.
        value is JsonObject && "properties" in meant -> refusedFields(value, meant, at)

        else -> emptyList()
    }
}

/** One of several shapes, told apart by their `action`. */
private fun refusedByShapes(value: JsonElement, shapes: List<JsonObject>, at: String): List<String> {
    val action = (value as? JsonObject)?.get("action")
    val shape = shapes.firstOrNull {
        action in it.properties()["action"]?.jsonObject?.get("enum")?.jsonArray.orEmpty()
    }
    return if (shape == null) listOf("$at has no shape for $action") else refused(value, shape, at)
}

private fun fits(value: JsonElement, type: String?): Boolean {
    val primitive = value as? JsonPrimitive
    val plain = primitive?.isString == false
    return when (type) {
        "string" -> primitive?.isString == true
        "integer" -> plain && primitive?.longOrNull != null
        "number" -> plain && primitive?.doubleOrNull != null
        "boolean" -> plain && primitive?.booleanOrNull != null
        "array" -> value is JsonArray
        else -> value is JsonObject
    }
}

private fun refusedFields(value: JsonObject, meant: JsonObject, at: String): List<String> =
    value.flatMap { (name, held) ->
        meant.properties()[name]?.let { refused(held, it.jsonObject, "$at.$name") }
            ?: listOf("$at.$name is not read by the server")
    } + (meant.required() - value.keys).map { "$at.$it is missing" }

/** Fields whose numbers outgrow 32 bits, or may: moments, days and sizes. */
private val wide = Regex("_(at|on|until)$|^size$")

/**
 * Where a type of the app expects more than the description promises: a field the server does not
 * name (which would read as its default for ever), one it may leave out or send as null without
 * the app being ready, or one of another kind.
 */
private fun unpromised(type: SerialDescriptor, schema: JsonObject, at: String): List<String> {
    val (meant, _) = Description.resolve(schema)
    val expected = when (type.kind) {
        StructureKind.CLASS, StructureKind.MAP -> "object"
        StructureKind.LIST -> "array"
        PrimitiveKind.STRING -> "string"
        PrimitiveKind.BOOLEAN -> "boolean"
        PrimitiveKind.INT, PrimitiveKind.LONG -> "integer"
        PrimitiveKind.FLOAT, PrimitiveKind.DOUBLE -> "number"
        else -> error("$at: a kind the check does not know, ${type.kind}")
    }
    // A named set of words is written as a string with its values.
    val kind = meant.text("type") ?: if ("enum" in meant) "string" else "object"
    return when {
        kind != expected -> listOf("$at is a $kind, not a $expected")

        type.kind == StructureKind.LIST ->
            unpromised(type.getElementDescriptor(0), meant.getValue("items").jsonObject, "$at[]")

        // An object the description leaves open, such as WebAuthn's JSON, has no values to check.
        type.kind == StructureKind.MAP -> meant["additionalProperties"]
            ?.let { unpromised(type.getElementDescriptor(1), it.jsonObject, "$at{}") }
            .orEmpty()

        type.kind == StructureKind.CLASS -> unpromisedFields(type, meant, at)

        else -> emptyList()
    }
}

private fun unpromisedFields(type: SerialDescriptor, meant: JsonObject, at: String): List<String> =
    (0 until type.elementsCount).flatMap { index ->
        val name = type.getElementName(index)
        val element = type.getElementDescriptor(index)
        val property = meant.properties()[name]?.jsonObject
        when {
            property == null -> listOf("$at.$name is not in the description")

            !type.isElementOptional(index) && name !in meant.required() -> listOf("$at.$name may be left out")

            !element.isNullable && Description.resolve(property).second -> listOf("$at.$name may be null")

            // The server writes many small numbers as 64 bits; times and sizes really need them.
            element.kind == PrimitiveKind.INT && wide.containsMatchIn(name) -> listOf("$at.$name needs 64 bits")

            else -> unpromised(element, property, "$at.$name")
        }
    }

private class Call(
    /** The method of [TrackletApi] this is. */
    val name: String,
    /** What the app reads from the answer. */
    val reads: KSerializer<*>? = null,
    val make: suspend TrackletApi.() -> Unit
)

private val line = Line(LineKind.Bullet, listOf(Span("a", true, true, true, true, "https://a.test", "u:x")), 1)

private val edits = listOf(
    IssueEdit.Title("t"),
    IssueEdit.State("s"),
    IssueEdit.SetPriority(Priority.High),
    IssueEdit.Assignee(null),
    IssueEdit.Delegate("g"),
    IssueEdit.Labels(listOf("l")),
    IssueEdit.InProject(null),
    IssueEdit.InCycle("c"),
    IssueEdit.Estimate(null),
    IssueEdit.Due(20_000)
)

private val calls = listOf(
    Call("signInOptions", AuthOptionsAnswer.serializer()) { signInOptions() },
    Call("requestCode") { requestCode("ada@demo.test") },
    Call("verifyCode", SessionAnswer.serializer()) { verifyCode("ada@demo.test", "123456") },
    Call("linkOwner", LinkOwnerAnswer.serializer()) { linkOwner("ml_a") },
    Call("followLink", SessionAnswer.serializer()) { followLink("ml_a") },
    Call("session", SessionAnswer.serializer()) { session() },
    Call("devSignIn", SessionAnswer.serializer()) { devSignIn("ada@demo.test") },
    Call("signOut") { signOut() },
    Call("restoreKeyQuestion", QuestionAnswer.serializer()) { restoreKeyQuestion() },
    Call("addRestoreKey") { addRestoreKey("q", "{}") },
    Call("restoreQuestion", QuestionAnswer.serializer()) { restoreQuestion() },
    Call("restoreSignIn", SessionAnswer.serializer()) { restoreSignIn("q", "{}") },
    Call("devices", ListSerializer(DeviceDto.serializer())) { devices() },
    Call("signOutDevice") { signOutDevice("d") },
    Call("accountPlan", AccountPlanDto.serializer()) { accountPlan() },
    Call("accountDeletion", DeletionPreviewDto.serializer()) { accountDeletion() },
    Call("requestDeletionCode") { requestDeletionCode() },
    Call("deleteAccount") { deleteAccount("123456", listOf("w")) },
    Call("report") { report("w", "i", "c", ReportReason.Other, "words", "k") },
    Call("blocks", ListSerializer(BlockedDto.serializer())) { blocks("w") },
    Call("setBlocked") { setBlocked("w", "u", true, "k") },
    Call("events") { events("w", after = 5).toList() },
    Call("directory", DirectoryAnswer.serializer()) { directory("w") },
    Call("issues", IssuePageAnswer.serializer()) {
        val everything = IssueQuery(
            assignee = "a",
            creator = "c",
            subscribed = true,
            team = "t",
            project = "p",
            text = "q",
            view = ListView(Grouping.Project),
            filter = IssueFilter(priorities = setOf(Priority.Low))
        )
        issues("w", everything, "next")
    },
    Call("cycles") { cycles("w", "t") },
    Call("createCycle") { createCycle("w", "c", NewCycle("t", 1, "Sprint", "Ship it", 20_000, 20_013), "k") },
    Call("updateCycle") { updateCycle("w", "c", CycleEdit("Sprint", 20_000, 20_013, "Ship it"), "k") },
    Call("createProject") {
        val project = NewProject("Atlas", "", ProjectStatus.Planned, "a", 20_000, null, "#5f64d5")
        createProject("w", "p", project, "k")
    },
    Call("createInitiative") {
        val initiative = NewInitiative("Grow", "", InitiativeStatus.Planned, "a", null, "#5f64d5")
        createInitiative("w", "i", initiative, 1, "k")
    },
    Call("startCycle") { startCycle("w", "c", 20_000, "k") },
    Call("rollOverCycle", RolledOverAnswer.serializer()) { rollOverCycle("w", "c", "k") },
    Call("dashboards") { dashboards("w") },
    Call("createDashboard") { createDashboard("w", "d", "Name", "u", 5, "k") },
    Call("dashboardTiles") { dashboardTiles("w", "d") },
    Call("setDashboardTiles") { setDashboardTiles("w", "d", "[]", "k") },
    Call("renameDashboard") { renameDashboard("w", "d", "Other", "k") },
    Call("deleteDashboard") { deleteDashboard("w", "d", "k") },
    Call("initiatives") { initiatives("w") },
    Call("postInitiativeUpdate") { postInitiativeUpdate("w", "i", "u", Health.AtRisk, "words", 5, "k") },
    Call("setInitiativeStatus") { setInitiativeStatus("w", "i", InitiativeStatus.Active, "k") },
    Call("archiveInitiative") { archiveInitiative("w", "i", 5, "k") },
    Call("insights", InsightsAnswer.serializer()) {
        val everything = IssueQuery(team = "t", filter = IssueFilter(priorities = setOf(Priority.Low)))
        insights("w", everything, InsightMeasure.LeadTime, Grouping.Project, Grouping.Priority)
    },
    Call("issue", IssueDetailAnswer.serializer()) { issue("w", "ENG-1") },
    Call("createIssue", IssueDto.serializer()) {
        val everything = NewIssue(
            teamId = "t",
            title = "One",
            description = "words",
            id = "i",
            stateId = "s",
            priority = Priority.Low,
            assigneeId = "a",
            delegateId = "g",
            labelIds = listOf("l"),
            projectId = "p",
            parentId = "r",
            estimate = 2,
            dueOn = 20_000,
            lines = listOf(line),
            subIssues = listOf("part")
        )
        createIssue("w", everything, "k")
    },
    Call("addComment", IssueDetailAnswer.serializer()) { addComment("w", "i", "c", listOf(line), "p", "k") },
    Call("editComment", IssueDetailAnswer.serializer()) { editComment("w", "i", "c", listOf(line), "k") },
    Call("deleteComment", IssueDetailAnswer.serializer()) { deleteComment("w", "i", "c", "k") },
    Call("saveDescription", DescriptionDto.serializer()) { saveDescription("w", "i", listOf(line), "v", "k") },
    Call("toggleReaction", IssueDetailAnswer.serializer()) { toggleReaction("w", "i", "👍", "c", "k") },
    Call("inbox", InboxAnswer.serializer()) { inbox("w") },
    Call("readNotice", InboxAnswer.serializer()) { readNotice("w", "n", true, "k") },
    Call("archiveNotice", InboxAnswer.serializer()) { archiveNotice("w", "n", "k") },
    Call("snoozeNotice", InboxAnswer.serializer()) { snoozeNotice("w", "n", 5, "k") },
    Call("snoozeNotice", InboxAnswer.serializer()) { snoozeNotice("w", "n", null, "k") },
    Call("readAllNotices", InboxAnswer.serializer()) { readAllNotices("w", 5, "k") },
    Call("setArchived") { setArchived("w", "i", true, "k") },
    Call("setArchived") { setArchived("w", "i", false, "k") },
    Call("rankIssue") { rankIssue("w", "i", listOf("a", "b"), 1, "k") },
    Call("setTrashed", IssueDetailAnswer.serializer()) { setTrashed("w", "i", true, "k") },
    Call("setTrashed", IssueDetailAnswer.serializer()) { setTrashed("w", "i", false, "k") },
    Call("duplicate", IssueDto.serializer()) { duplicate("w", "i", "k") },
    Call("relate", IssueDetailAnswer.serializer()) { relate("w", "i", RelationKind.BlockedBy, "j", "k") },
    Call("unrelate", IssueDetailAnswer.serializer()) { unrelate("w", "i", "r", "k") },
    Call("milestones") { milestones("w", "p") },
    Call("allMilestones") { allMilestones("w") },
    Call("cycleProgress", ProgressAnswer.serializer()) { cycleProgress("w", "c") },
    Call("setMilestone") { setMilestone("w", "i", null, "k") },
    Call("descriptionVersion", DescriptionVersionDetailDto.serializer()) { descriptionVersion("w", "i", "v") },
    Call("reminder") { reminder("w", "i") },
    Call("setReminder") { setReminder("w", "u", "i", 5, "k") },
    Call("forgetReminder") { forgetReminder("w", "r", "k") },
    Call("setSubscription") { setSubscription("w", "u", "i", true, 5, "k") },
    Call("restoreNotice") { restoreNotice("w", "u", "n", "k") },
    Call("attachmentLink") { attachmentLink("w", "a") },
    Call("attach") { attach("w", NewAttachment("a", "i", "a.png", "image/png", 1), byteArrayOf(1), "k") },
    Call("diagram", DiagramAnswer.serializer()) { diagram("graph TD; a-->b") },
    Call("linkPreview", LinkPreviewAnswer.serializer()) { linkPreview("w", "https://loom.com/share/a") },
    Call("linkPreviewThumbnail") { linkPreviewThumbnail("w", "p") },
    Call("projects", ListSerializer(ProjectInfoDto.serializer())) { projects("w") },
    Call("views") { views("w") },
    Call("saveView") { saveView("w", "u", ViewDraft(null, "Mine", null, false), "k") },
    Call("saveView") {
        saveView(
            "w",
            "u",
            ViewDraft("v", "Mine", "t", true, IssueFilter(statuses = setOf(StateKind.Done)) to ListView()),
            "k"
        )
    },
    Call("deleteView") { deleteView("w", "v", "k") },
    Call("documents") { documents("w") },
    Call("createDocument") { createDocument("w", "d", null, "u", 1L, "k") },
    Call("saveDocument") { saveDocument("w", "d", "t", emptyList(), "b", "k") },
    Call("archiveDocument") { archiveDocument("w", "d", 1L, "k") },
    Call("documentComments") { documentComments("w", "d") },
    Call("addDocumentComment") {
        addDocumentComment("w", Document("d", "t"), DocumentComment("c", "u", body = "b"), "k")
    },
    Call("resolveDocumentComment") { resolveDocumentComment("w", "c", 1L, "k") },
    Call("documentVersions") { documentVersions("w", "d") },
    Call("agentChats") { agentChats("w") },
    Call("agentChat") { agentChat("w", "c") },
    Call("askAgent") { askAgent("w", "p", null, "k") },
    Call("importIssues") { importIssues("w", "t", "a,b", listOf(ImportColumn.Title, null), true, "k") },
    Call("triageQueue") { triageQueue("w", "t", true) },
    Call("decideTriage") { decideTriage("w", "i", TriageVerdict.Snooze(3), "k") },
    Call("teamArchive") { teamArchive("w", "t") },
    Call("stopAgent") { stopAgent("w", "r", "k") },
    Call("decideAgentApproval") { decideAgentApproval("w", "a", true, 3, "k") },
    Call("undoAgentCall") { undoAgentCall("w", "c", "k") },
    Call("projectUpdates") { projectUpdates("w", "p") },
    Call("projectDependencies") { projectDependencies("w") },
    Call("setProjectDates") { setProjectDates("w", "p", 1L, 2L, "k") },
    Call("setProjectStatus") { setProjectStatus("w", "p", ProjectStatus.Completed, "k") },
    Call("setProjectLead") { setProjectLead("w", "p", "u", "k") },
    Call("postProjectUpdate") { postProjectUpdate("w", "p", "u", Health.AtRisk, "words", 5, "k") },
    Call("mailPrefs") { mailPrefs("w", "u") },
    Call("shortcuts") { shortcuts("w", "u") },
    Call("setFavorite") { setFavorite("w", "u", Favorite(FavoriteKind.Team, "t", "Eng"), true, "k") },
    Call("setFavorite") { setFavorite("w", "u", Favorite(FavoriteKind.Team, "t", "Eng"), false, "k") },
    Call("setBarProject") { setBarProject("w", "u", "p", "k") },
    Call("pushPlatforms", PushAnswer.serializer()) { pushPlatforms() },
    Call("registerPush") { registerPush(PushPlatform.Ios, "abc", true) },
    Call("pushPrefs", PushPrefsBody.serializer()) { pushPrefs("w") },
    Call("setPushPrefs") { setPushPrefs("w", PushPrefs(2)) },
    Call("setMailPrefs") { setMailPrefs("w", "u", MailPrefs(), "k") },
    Call("setAvatar") { setAvatar("w", "u", AvatarLook("cat", "wink"), "k") },
    Call("setAvatar") { setAvatar("w", "u", null, "k") },
    Call("setPersonColor") { setPersonColor("w", "u", "#3c7fdd", "k") },
    Call("setProjectIcon") { setProjectIcon("w", "p", "rocket-launch", "k") },
    Call("setProjectIcon") { setProjectIcon("w", "p", null, "k") },
    Call("setProjectColor") { setProjectColor("w", "p", "#3c7fdd", "k") }
) + edits.map { edit -> Call("editIssue", IssueDto.serializer()) { editIssue("w", "i", edit, "k") } }

/**
 * The app against the server's own description of its API: a change there that this version could
 * not follow fails the build here.
 */
class ContractTest {
    private val wrong = mutableListOf<String>()

    /** A server that answers every described operation with a sample of what it describes. */
    private fun server(call: Call, least: Boolean) = KtorTrackletApi(
        AppInfo("1.0", "Test phone"),
        MockEngine { request ->
            val path = request.url.encodedPath
            // Uploading is the desktop's route, which the web API's description does not hold; the
            // server's own tests do.
            if (path.endsWith("core/attachments/presign")) {
                return@MockEngine respond(
                    """{"url":"http://server.test/store/a","s3_key":"k"}""",
                    headers = headersOf(HttpHeaders.ContentType, "application/json")
                )
            }
            if (path.startsWith("/store/")) return@MockEngine respond("")
            // Outside the web API as well; TrackletApiTest reads this shape.
            if (path.endsWith("/me/billing")) {
                return@MockEngine respond(
                    """{"enabled":true,"plan":false,"credits_left":1,"monthly_credits":1,"storage_used_bytes":0}""",
                    headers = headersOf(HttpHeaders.ContentType, "application/json")
                )
            }
            // The agent's routes sit outside the web API, so its description does not hold them; the
            // wire tests read these same shapes.
            if ("/ai/" in path) {
                val body = when {
                    path.endsWith("/ai/chats") -> """{"chats":[],"unavailable":null}"""
                    path.contains("/ai/chats/") -> """{"id":"c","turns":[]}"""
                    path.endsWith("/ai/runs") -> """{"id":"r","chat":"c"}"""
                    else -> """{"cancelled":true}"""
                }
                return@MockEngine respond(body, headers = headersOf(HttpHeaders.ContentType, "application/json"))
            }
            val operation = Description.operation(request.method.value.lowercase(), path)
            if (operation == null) {
                wrong += "${call.name}: no ${request.method.value} $path"
                return@MockEngine respond("{}")
            }
            val unknown = request.url.parameters.names() - Description.queryParameters(operation)
            if (unknown.isNotEmpty()) wrong += "${operation.name}: no parameter $unknown"

            val takes = Description.content(operation.body["requestBody"])
            val sent = request.body.toByteArray().decodeToString()
            when {
                sent.isEmpty() -> if (takes != null) wrong += "${operation.name}: a body is expected"
                takes == null -> wrong += "${operation.name}: no body is read"
                else -> wrong += refused(Json.parseToJsonElement(sent), takes, "${operation.name} sends")
            }

            val responses = operation.body.getValue("responses").jsonObject
            // A download is answered by sending the caller on.
            if ("307" in responses && "200" !in responses) {
                return@MockEngine respond(
                    "",
                    HttpStatusCode.TemporaryRedirect,
                    headersOf(HttpHeaders.Location, "http://files.test/a")
                )
            }
            val answers = Description.content(responses["200"])
            if (call.reads != null) {
                if (answers == null) {
                    wrong += "${operation.name}: answers nothing the app can read"
                } else {
                    wrong += unpromised(call.reads.descriptor, answers, "${operation.name} answers")
                }
            }
            respond(
                answers?.let { sample(it, least).toString() } ?: "{}",
                headers = headersOf(HttpHeaders.ContentType, "application/json")
            )
        },
        system = "android"
    ).apply { connect("http://server.test") }

    @Test
    fun everyRequestAndEveryAnswerTheAppUsesIsDescribed() = runTest {
        calls.forEach { call ->
            listOf(false, true).forEach { least ->
                val outcome = runCatching { call.make(server(call, least)) }
                outcome.exceptionOrNull()?.let {
                    wrong += "${call.name} (${if (least) "least" else "full"} answer): ${it.cause ?: it}"
                }
            }
        }

        assertEquals(emptyList(), wrong.distinct())
    }

    @Test
    fun everyRequestOfTheApiIsCheckedHere() {
        val local = setOf("connect", "resume", "getSessionSecret", "getUpdateRequired")

        val requests = TrackletApi::class.java.methods.map { it.name }.toSet() - local

        assertEquals(requests, calls.map { it.name }.toSet())
    }

    /** The words of the layout and filter parameters, which the description leaves as text. */
    @Test
    fun theServerKnowsEveryWayAListCanBeLaidOut() {
        val server = File(checkNotNull(System.getProperty("tracklet.openapi")))
            .resolveSibling("../../crates/server/src/web/issues/display.rs").readText()

        val unknown = (Grouping.entries + Ordering.entries + Completed.entries)
            .map { it.name }
            .filter { !Regex("\\b$it,").containsMatchIn(server) }

        assertEquals(emptyList(), unknown)
    }

    /** The rows the app writes and reads by field name, which the description leaves open. */
    @Test
    fun theServersRowsHaveTheFieldsTheAppNames() {
        val entities = File(checkNotNull(System.getProperty("tracklet.openapi")))
            .resolveSibling("../../crates/model/src/entities.rs").readText()
        val named = mapOf(
            "Milestone" to listOf("project_id", "name", "sort_key"),
            "IssueMilestone" to listOf("issue_id", "milestone_id"),
            "Reminder" to listOf("user_id", "issue_id", "queue_id", "due_at"),
            "NotificationState" to listOf("user_id", "notification_id", "archived_at"),
            "View" to listOf("owner_id", "team_id", "name", "filter", "shared"),
            "ProjectUpdate" to listOf("project_id", "author_id", "health", "body", "created_at"),
            "EmailPrefs" to listOf("user_id", "enabled", "digest", "kinds"),
            "Favorite" to listOf("user_id", "kind", "target_id", "label", "created_at")
        )

        val missing = named.flatMap { (entity, fields) ->
            val declared = entities.substringAfter("entity!($entity,").substringBefore("});")
            fields.filterNot { "$it:" in declared }.map { "$entity.$it" }
        }

        assertEquals(emptyList(), missing)
    }

    @Test
    fun theAppNumbersFavoritesAsTheServerDoes() {
        val entities = File(checkNotNull(System.getProperty("tracklet.openapi")))
            .resolveSibling("../../crates/model/src/entities.rs").readText()
        fun declared(name: String) =
            Regex("FAVORITE_$name: i64 = (\\d+);").find(entities)?.groupValues?.get(1)?.toLong()

        val server = FavoriteKind.entries.map { declared(it.name.uppercase()) }

        assertEquals(FavoriteKind.entries.map { it.number }, server)
        assertEquals(BAR_ROW, declared("BAR"))
    }

    @Test
    fun theServerKnowsEveryRelationTheAppSends() {
        assertEquals(
            emptyList(),
            RelationKind.entries.map { it.word() }.filter {
                it !in
                    Description.values("RelationKind")
            }
        )
    }

    @Test
    fun aConflictIsDescribed() {
        assertEquals(
            emptyList(),
            unpromised(ConflictAnswer.serializer().descriptor, Description.schema("DescriptionConflict"), "conflict")
        )
    }

    @Test
    fun aRefusedDeletionIsDescribedAndEveryWordOfItKnown() {
        assertEquals(
            emptyList(),
            unpromised(DeletionRefusedAnswer.serializer().descriptor, Description.schema("DeletionRefused"), "refused")
        )
        val preview = DeletionPreviewDto("a", emptyList(), GoesDto(1, 0, 0, 0), "Deleted user", true)
        // A word the app does not know would be read as another one.
        val reasons = Description.values("Refusal").map { DeletionRefusedAnswer("", it, preview).refusal().name }
        assertEquals(
            listOf("HandoverNeeded", "PreviewChanged", "WorkspaceDeletionUnsupported", "InProgress"),
            reasons
        )
        val fates = Description.values("Outcome").map {
            WorkspaceOutcomeDto("w", "s", "S", it, 0, 0).toModel().fate.name
        }
        assertEquals(listOf("Leave", "HandoverNeeded", "DeletedWithYou"), fates)
    }

    @Test
    fun whatTheStreamCarriesIsDescribed() {
        val carried = mapOf("ChangeEvent" to ChangeDto.serializer(), "ReadyEvent" to ReadyDto.serializer())

        val wrong = carried.flatMap { (name, reads) ->
            unpromised(reads.descriptor, Description.schema(name), name)
        }

        assertEquals(emptyList(), wrong)
    }

    @Test
    fun theAppKnowsEveryWordTheServerUses() {
        val lines = Description.values("LineKind")
        assertEquals(lines, lines.map { LineDto(it).toModel().kind.name.lowercase() })

        val link = IssueLinkDto("i", "ENG-1", "One", "s")
        val unknown = Description.values("RelationKind").filter { RelationDto("r", it, link).toModel() == null }
        assertEquals(emptyList(), unknown)

        assertEquals(true, appName in Description.values("NativeApp"))
    }
}
