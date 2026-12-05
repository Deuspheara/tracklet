package app.tavren.tracklet.presentation.commands

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The registry is a part of the desktop app's keymap: the same key, the same action, the same context. */
class DesktopKeymapTest {
    // Context to its bindings, key to action, as crates/desktop/keymap.default.json writes them.
    private val desktop: Map<String, Map<String, String>> = run {
        val file = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "crates/desktop/keymap.default.json") }
            .first { it.exists() }
        Json.parseToJsonElement(file.readText()).jsonArray.associate { block ->
            val o = block.jsonObject
            val context = o["context"]?.jsonPrimitive?.content ?: ""
            context to o.getValue("bindings").jsonObject.mapValues { it.value.jsonPrimitive.content }
        }
    }

    @Test
    fun everyShortcutIsTheDesktopsOwn() {
        val wrong = Shortcuts.all.mapNotNull { shortcut ->
            val bindings =
                desktop[shortcut.scope.desktop] ?: return@mapNotNull "no context \"${shortcut.scope.desktop}\""
            val written = bindings.entries.firstOrNull { (key, _) -> KeyBinding.parse(key) == shortcut.keys }
            when {
                written == null -> "${shortcut.command}: no ${shortcut.keys.label(KeyStyle.Words)} in ${shortcut.scope}"

                written.value != shortcut.command.desktop ->
                    "${shortcut.command}: ${written.key} is ${written.value} on the desktop"

                else -> null
            }
        }
        assertEquals(emptyList(), wrong)
    }

    @Test
    fun everyKeyTheDesktopGivesACommandInAScopeIsGivenHereToo() {
        // Where a command is in the registry, it has all of the scope's desktop keys but the Control
        // twins of Command ones, which are the same keys here.
        val missing = Shortcuts.all.map { it.command to it.scope }.distinct().flatMap { (command, scope) ->
            val ours = Shortcuts.all.filter { it.command == command && it.scope == scope }.map { it.keys }.toSet()
            desktop.getValue(scope.desktop).filterValues { it == command.desktop }.keys
                .map(KeyBinding::parse)
                .filter { it !in ours }
                .map { "$command in $scope: ${it.label(KeyStyle.Words)}" }
        }
        assertEquals(emptyList(), missing)
    }

    @Test
    fun noTwoCommandsShareAKeyInOneScope() {
        val clashes = Shortcuts.all.groupBy { it.scope to it.keys }.filterValues { it.size > 1 }.keys
        assertTrue(clashes.isEmpty(), "$clashes")
    }
}
