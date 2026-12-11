/**
 * The command palette of a wide window (Ctrl+K), as the desktop app's
 * (`crates/desktop/src/app/actions/palette.rs`) and the iPad's: the actions on the issue in front
 * first, then going somewhere, creating, and every project, view and team by name; typed words keep
 * the best eight by the shared fuzzy match (`presentation/palette/Palette.kt`), and from two
 * characters the issues the shared search finds follow. Each entry shows its key. The arrows choose,
 * Enter runs, Escape closes.
 *
 * A tablet draws it as a Material 3 search view (style v2 of `prototypes/large-screens`); a laptop
 * keeps the desktop app's look (v1). A phone has none.
 */
package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.materialTones
import app.tavren.tracklet.feature.browse.BrowseSection
import app.tavren.tracklet.feature.browse.BrowseViewModel
import app.tavren.tracklet.feature.search.Hit
import app.tavren.tracklet.feature.search.SearchType
import app.tavren.tracklet.feature.search.SearchViewModel
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.KeyStyle
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.commands.Shortcuts
import app.tavren.tracklet.presentation.layout.Pane
import app.tavren.tracklet.presentation.palette.PALETTE_SHOWN
import app.tavren.tracklet.presentation.palette.PaletteEntry
import app.tavren.tracklet.presentation.palette.PaletteGroup
import app.tavren.tracklet.presentation.palette.paletteResults
import org.koin.compose.koinInject
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** What choosing an entry does. */
sealed interface PaletteTarget {
    /** A command: the page in front's (an issue's actions) or the window's. */
    data class Run(val command: Command) : PaletteTarget

    /** A project, a view, a team or an issue, opened in its place. */
    data class Open(val target: Favorite) : PaletteTarget
}

/** One line of the palette. `group` is its heading; `keys` the keycaps of its shortcut. */
data class PaletteItem(
    val id: String,
    val group: String,
    val title: String,
    val target: PaletteTarget,
    val keys: List<String> = emptyList(),
    /** `#rrggbb` for a project or a team, or empty. */
    val color: String = "",
    /** For an issue found. */
    val status: StateKind? = null
)

/** The actions on an issue, in the desktop palette's order, as the issue page answers them. */
internal val PALETTE_ISSUE_ACTIONS = listOf(
    Command.PickStatus,
    Command.PickAssignee,
    Command.PickPriority,
    Command.PickLabel,
    Command.PickDue,
    Command.PickEstimate,
    Command.AddSubIssue,
    Command.AddRelation
)

/** Going somewhere, and the window's own commands. */
private val PALETTE_GENERAL get() = listOf(
    Command.GoInbox to SharedWords.groupGoTo,
    Command.GoMyIssues to SharedWords.groupGoTo,
    Command.GoProjects to SharedWords.groupGoTo,
    Command.GoViews to SharedWords.groupGoTo,
    Command.GoCycles to SharedWords.groupGoTo,
    Command.GoInitiatives to SharedWords.groupGoTo,
    Command.GoTeam to SharedWords.groupGoTo,
    Command.OpenSearch to SharedWords.groupGoTo,
    Command.CreateIssue to SharedWords.groupGeneral,
    Command.OpenSettings to SharedWords.groupGeneral,
    Command.OpenHelp to SharedWords.groupGeneral
)

/** Where a command's key counts, the most particular first. */
private val KEY_SCOPES = listOf(Scope.Issue, Scope.List, Scope.App, Scope.Global)

/** The keycaps of `command`'s key, as Android writes them: `Ctrl`, `Shift`, `C`; `G`, `I`. */
internal fun paletteKeys(command: Command): List<String> {
    val binding = KEY_SCOPES.firstNotNullOfOrNull { Shortcuts.keysFor(command, it) } ?: return emptyList()
    return binding.chords.flatMap { it.label(KeyStyle.Words).split("+") }
}

/**
 * The palette's lines for `words`: `issueActions` when an issue's page is in front, `places` the
 * workspace's projects, views and teams by name, `found` what the shared search found.
 */
internal fun paletteItems(
    words: String,
    issueActions: Boolean,
    places: List<Pair<Favorite, String>>,
    found: List<Hit>
): List<PaletteItem> {
    val known = mutableMapOf<String, PaletteItem>()
    val entries = mutableListOf<PaletteEntry>()
    fun add(item: PaletteItem, group: PaletteGroup) {
        known[item.id] = item
        entries += PaletteEntry(item.id, item.title, group)
    }
    if (issueActions) {
        PALETTE_ISSUE_ACTIONS.forEach { command ->
            add(command.item(SharedWords.menuIssue), PaletteGroup.IssueAction)
        }
    }
    PALETTE_GENERAL.forEach { (command, group) -> add(command.item(group), PaletteGroup.Other) }
    places.forEach { (place, color) ->
        val group = when (place.kind) {
            FavoriteKind.Project -> SharedWords.navProjects
            FavoriteKind.View -> SharedWords.navViews
            FavoriteKind.Team -> SharedWords.navTeams
            FavoriteKind.Issue -> SharedWords.navIssues
        }
        add(
            PaletteItem("${place.kind.name}-${place.id}", group, place.name, PaletteTarget.Open(place), color = color),
            PaletteGroup.Other
        )
    }
    val typed = words.trim()
    val shown = paletteResults(entries, typed, issueActions).mapNotNull { known[it.id] }
    // The issues the shared search found, after the rest, from two characters as on the desktop.
    if (typed.length < 2) return shown
    val issues = found.filter { it.target.kind == FavoriteKind.Issue }.take(PALETTE_SHOWN).map { hit ->
        PaletteItem(
            "issue-${hit.target.id}",
            SharedWords.navIssues,
            hit.target.name,
            PaletteTarget.Open(hit.target),
            status = hit.status?.kind
        )
    }
    return shown + issues
}

private fun Command.item(group: String) =
    PaletteItem("command-$name", group, title, PaletteTarget.Run(this), paletteKeys(this))

/**
 * The palette over the window, fed by the shared search and the workspace's places. `issueId` is
 * the issue whose page is in front, whose actions come first; `onChoose` runs what was chosen
 * once the palette is closed.
 */
@Composable
fun CommandPalette(look: Look, issueId: String?, onChoose: (PaletteTarget) -> Unit, onClose: () -> Unit) {
    val issues: IssueRepository = koinInject()
    val kept by remember(issueId) { issues.known(listOfNotNull(issueId)) }.collectAsStateWithLifecycle(emptyMap())
    // The issue as its row names it; its id until the phone has it.
    val issue = issueId?.let { id -> kept[id]?.let { "${it.identifier}  ${it.title}".trim() } ?: id }
    val search: SearchViewModel = koinViewModel(key = "palette-search")
    val projects = paletteBrowse(BrowseSection.Projects)
    val views = paletteBrowse(BrowseSection.Views)
    val teams = paletteBrowse(BrowseSection.Teams)
    var words by remember { mutableStateOf("") }
    LaunchedEffect(Unit) {
        search.look(SearchType.Issues)
        listOf(projects, views, teams).forEach { it.shown() }
    }
    // The shared search looks for issues from two characters, as the desktop's does.
    LaunchedEffect(words) { search.type(if (words.trim().length >= 2) words else "") }
    val found by search.state.collectAsStateWithLifecycle()
    val places = listOf(projects, views, teams).flatMap { model ->
        val state by model.state.collectAsStateWithLifecycle()
        state.groups.flatMap { group -> group.rows.map { it.target to it.color } }
    }
    val items = remember(words, issue, places, found.hits) {
        paletteItems(words, issue != null, places, found.hits)
    }
    PaletteView(look, issue, words, { words = it }, items, { item ->
        onClose()
        onChoose(item.target)
    }, onClose)
}

@Composable
private fun paletteBrowse(section: BrowseSection): BrowseViewModel =
    koinViewModel(key = "palette-${section.name}") { parametersOf(section) }

/** The palette as drawn, with the lines given: what a screenshot shows. */
@Composable
internal fun PaletteView(
    look: Look,
    issue: String?,
    words: String,
    onWords: (String) -> Unit,
    items: List<PaletteItem>,
    onRun: (PaletteItem) -> Unit,
    onClose: () -> Unit
) {
    val style = paletteStyle(look)
    var at by remember { mutableIntStateOf(0) }
    LaunchedEffect(items) { at = 0 }
    val field = remember { FocusRequester() }
    LaunchedEffect(field) { runCatching { field.requestFocus() } }
    val list = rememberLazyListState()
    LaunchedEffect(at) { if (items.isNotEmpty()) list.animateScrollToItem(rowIndex(items, at)) }
    val keys = Modifier.onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        when (event.key) {
            Key.DirectionDown -> true.also { at = (at + 1).coerceAtMost((items.size - 1).coerceAtLeast(0)) }
            Key.DirectionUp -> true.also { at = (at - 1).coerceAtLeast(0) }
            Key.Enter, Key.NumPadEnter -> true.also { items.getOrNull(at)?.let(onRun) }
            Key.Escape -> true.also { onClose() }
            else -> false
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // The list ends above an on-screen keyboard when there is no hardware one.
        val room = (maxHeight - 64.dp - 160.dp).coerceIn(120.dp, 440.dp)
        // The scrim closes the palette, as Escape does.
        Box(
            Modifier
                .fillMaxSize()
                .background(Tracklet.colors.overlay)
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { onClose() }
                .semantics { contentDescription = SharedWords.navClosePalette }
        )
        val shape = RoundedCornerShape(style.radius)
        Column(
            Modifier
                .align(Alignment.TopCenter)
                .padding(top = 64.dp, start = Space.xl, end = Space.xl)
                .widthIn(max = 640.dp)
                .fillMaxWidth()
                .shadow(24.dp, shape)
                .clip(shape)
                .background(style.surface)
                .then(if (style.border != null) Modifier.border(1.dp, style.border, shape) else Modifier)
                .then(keys)
        ) {
            if (issue != null) IssuePill(issue, style)
            SearchField(words, onWords, style, field) { items.getOrNull(at)?.let(onRun) }
            HorizontalDivider(color = style.divider)
            LazyColumn(
                Modifier.heightIn(max = room),
                state = list,
                contentPadding = PaddingValues(6.dp)
            ) {
                if (items.isEmpty()) {
                    item { Heading(SharedWords.navNoResults) }
                }
                itemsIndexed(items, key = { _, item -> item.id }) { index, item ->
                    Column {
                        if (index == 0 || items[index - 1].group != item.group) Heading(item.group)
                        Line(item, index == at, style) { onRun(item) }
                    }
                }
            }
        }
    }
}

/** Where line `at` is among the list's items: one each, the headings drawn with their line. */
private fun rowIndex(items: List<PaletteItem>, at: Int) = at.coerceIn(0, (items.size - 1).coerceAtLeast(0))

/** The issue the palette acts on, above the field. */
@Composable
private fun IssuePill(issue: String, style: PaletteStyle) {
    Box(
        Modifier
            .padding(start = 14.dp, top = 12.dp)
            .height(22.dp)
            .clip(RoundedCornerShape(style.pillRadius))
            .background(Tracklet.colors.controlActive)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            issue,
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = 320.dp)
        )
    }
}

@Composable
private fun SearchField(
    words: String,
    onWords: (String) -> Unit,
    style: PaletteStyle,
    focus: FocusRequester,
    onGo: () -> Unit
) {
    val colors = Tracklet.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = style.fieldHeight).padding(horizontal = style.fieldPadding),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (style.searchIcon) {
            Icon(TrackletIcons.Search, null, tint = colors.textSecondary, modifier = Modifier.size(20.dp))
        }
        val text = TextStyle(fontSize = style.fieldText, color = colors.text)
        BasicTextField(
            words,
            onWords,
            Modifier.weight(1f).focusRequester(focus).semantics { contentDescription = SharedWords.navCommandOrSearch },
            textStyle = text,
            singleLine = true,
            cursorBrush = SolidColor(colors.accent),
            keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { onGo() }),
            decorationBox = { field ->
                // As tall as a finger needs, the words in the middle.
                Box(Modifier.heightIn(min = 44.dp), contentAlignment = Alignment.CenterStart) {
                    if (words.isEmpty()) {
                        Text(
                            SharedWords.navTypeCommand,
                            style = text.copy(color = colors.textQuaternary),
                            maxLines = 1
                        )
                    }
                    field()
                }
            }
        )
    }
}

@Composable
private fun Heading(name: String) {
    Text(
        name,
        style = Tracklet.type.caption.copy(fontSize = 11.5.sp),
        color = Tracklet.colors.textQuaternary,
        modifier = Modifier.padding(start = 10.dp, top = 8.dp, bottom = 4.dp).semantics { heading() }
    )
}

@Composable
private fun Line(item: PaletteItem, on: Boolean, style: PaletteStyle, onClick: () -> Unit) {
    val colors = Tracklet.colors
    Row(
        Modifier
            .fillMaxWidth()
            .height(style.rowHeight)
            .clip(RoundedCornerShape(style.rowRadius))
            .background(if (on) style.selected else Color.Transparent)
            .clickable(onClick = onClick)
            .semantics { selected = on }
            .padding(horizontal = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.size(20.dp), contentAlignment = Alignment.Center) { LineIcon(item) }
        Text(
            item.title,
            style = Tracklet.type.secondary.copy(fontSize = style.rowText),
            color = if (on) style.onSelected else colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (item.keys.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { item.keys.forEach { KeyCap(it) } }
        }
    }
}

@Composable
private fun KeyCap(label: String) {
    val colors = Tracklet.colors
    Box(
        Modifier
            .heightIn(min = 18.dp)
            .widthIn(min = 18.dp)
            .clip(RoundedCornerShape(4.dp))
            .background(colors.controlActive)
            .padding(horizontal = 5.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(label, style = TextStyle(fontSize = 11.sp), color = colors.textTertiary, maxLines = 1)
    }
}

@Composable
private fun LineIcon(item: PaletteItem) {
    val colors = Tracklet.colors
    item.status?.let { return StatusGlyph(it, "", size = 15.dp) }
    val target = item.target
    if (target is PaletteTarget.Open && target.target.kind == FavoriteKind.Project) {
        return ProjectMark(Companions.icon(target.target.id), item.color, size = 16.dp)
    }
    val (icon, tint) = when (target) {
        is PaletteTarget.Run -> commandIcon(target.command) to colors.textTertiary

        is PaletteTarget.Open -> when (target.target.kind) {
            FavoriteKind.Project -> TrackletIcons.Projects to item.color.tint()
            FavoriteKind.View -> TrackletIcons.Views to colors.textTertiary
            FavoriteKind.Team -> TrackletIcons.Teams to item.color.tint()
            FavoriteKind.Issue -> TrackletIcons.Issue to colors.textTertiary
        }
    }
    Icon(icon, null, tint = tint, modifier = Modifier.size(16.dp))
}

@Composable
private fun String.tint(): Color = if (isEmpty()) Tracklet.colors.textTertiary else colorOf(this)

private fun commandIcon(command: Command): ImageVector = when (command) {
    Command.PickStatus -> TrackletIcons.StatusProgress
    Command.PickAssignee -> TrackletIcons.Person
    Command.PickPriority -> TrackletIcons.PriorityHigh
    Command.PickLabel -> TrackletIcons.Label
    Command.PickDue -> TrackletIcons.Calendar
    Command.PickEstimate -> TrackletIcons.Estimate
    Command.AddSubIssue -> TrackletIcons.SubIssue
    Command.AddRelation -> TrackletIcons.Link
    Command.GoInbox -> TrackletIcons.Inbox
    Command.GoMyIssues -> TrackletIcons.MyIssues
    Command.GoProjects -> TrackletIcons.Projects
    Command.GoViews -> TrackletIcons.Views
    Command.GoCycles -> TrackletIcons.Cycle
    Command.GoInitiatives -> TrackletIcons.Workspace
    Command.GoTeam -> TrackletIcons.Teams
    Command.OpenSearch -> TrackletIcons.Search
    Command.CreateIssue -> TrackletIcons.Compose
    Command.OpenSettings -> TrackletIcons.Settings
    else -> TrackletIcons.More
}

/** The palette's measures and tones in one look. */
private data class PaletteStyle(
    val radius: Dp,
    val surface: Color,
    val border: Color?,
    val divider: Color,
    val searchIcon: Boolean,
    val fieldHeight: Dp,
    val fieldPadding: Dp,
    val fieldText: androidx.compose.ui.unit.TextUnit,
    val rowHeight: Dp,
    val rowRadius: Dp,
    val rowText: androidx.compose.ui.unit.TextUnit,
    val selected: Color,
    val onSelected: Color,
    val pillRadius: Dp
)

/**
 * A tablet's palette is a Material 3 search view: 28 corners on the high surface, a 64 high search
 * row with its glyph, 56 high lines lit in the secondary container. A laptop's is the desktop's:
 * 14 corners on the popover with a strong border, 38 high lines.
 */
@Composable
private fun paletteStyle(look: Look): PaletteStyle {
    val colors = Tracklet.colors
    return if (look == Look.Material) {
        val tones = materialTones()
        PaletteStyle(
            radius = 28.dp,
            surface = tones.surfaceHigh,
            border = null,
            divider = tones.outline,
            searchIcon = true,
            fieldHeight = 64.dp,
            fieldPadding = 20.dp,
            fieldText = 17.sp,
            rowHeight = 56.dp,
            rowRadius = 16.dp,
            rowText = 14.sp,
            selected = tones.secondary,
            onSelected = tones.onSecondary,
            pillRadius = 8.dp
        )
    } else {
        PaletteStyle(
            radius = 14.dp,
            surface = colors.popover,
            border = colors.borderStrong,
            divider = colors.borderPanel,
            searchIcon = false,
            fieldHeight = 48.dp,
            fieldPadding = 16.dp,
            fieldText = 15.sp,
            // The desktop's 38, made 44: a laptop's screen may be touched too.
            rowHeight = 44.dp,
            rowRadius = 8.dp,
            rowText = 13.sp,
            selected = colors.popoverHover,
            onSelected = colors.text,
            pillRadius = 6.dp
        )
    }
}

/** Open what the palette found: an issue beside the list in front when there is room. */
fun TabStack.openFound(target: Favorite) = open(target, if (split) Pane.List else Pane.Single)
