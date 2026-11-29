package app.tavren.tracklet.data

import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.Vault
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

private const val THEME = "theme"

/**
 * How the app looks. It belongs to the phone, not to an account: the sign-in screen wears it too,
 * and it is known at once, so that no screen is first drawn the other way.
 */
class Appearance(private val vault: Vault) {
    private val chosen = MutableStateFlow(
        ThemeChoice.entries.firstOrNull { it.name == vault.read(THEME) } ?: ThemeChoice.System
    )

    val theme: StateFlow<ThemeChoice> = chosen.asStateFlow()

    fun choose(theme: ThemeChoice) {
        vault.write(THEME, theme.name)
        chosen.value = theme
    }
}
