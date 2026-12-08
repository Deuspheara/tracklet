package app.tavren.tracklet.android

import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Covers
import app.tavren.tracklet.designsystem.LocalCovers
import app.tavren.tracklet.designsystem.LocalFloatingBarHeight
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalPageKeys
import app.tavren.tracklet.designsystem.LocalPropertiesRail
import app.tavren.tracklet.designsystem.LocalShortcutsSheet
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.PageKeys
import app.tavren.tracklet.designsystem.PopoverFrame
import app.tavren.tracklet.designsystem.ShortcutsSheet
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.backShrinks
import app.tavren.tracklet.designsystem.rememberShortcutsHelper
import app.tavren.tracklet.designsystem.rises
import app.tavren.tracklet.designsystem.shellKeys
import app.tavren.tracklet.designsystem.sinks
import app.tavren.tracklet.feature.issues.list.LocalNotifications
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.KeySequencer
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.commands.Shortcuts
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.shared.AppTab
import app.tavren.tracklet.shared.CommandPalette
import app.tavren.tracklet.shared.FloatingBar
import app.tavren.tracklet.shared.FloatingBarHeight
import app.tavren.tracklet.shared.FollowPageLinks
import app.tavren.tracklet.shared.FollowShares
import app.tavren.tracklet.shared.FrameActions
import app.tavren.tracklet.shared.LocalSidebarMemory
import app.tavren.tracklet.shared.NavRail
import app.tavren.tracklet.shared.NewIssueSheet
import app.tavren.tracklet.shared.PaletteTarget
import app.tavren.tracklet.shared.SettingsSheet
import app.tavren.tracklet.shared.Sidebar
import app.tavren.tracklet.shared.SwitcherMenu
import app.tavren.tracklet.shared.TabDisplay
import app.tavren.tracklet.shared.WideFrame
import app.tavren.tracklet.shared.barTabs
import app.tavren.tracklet.shared.currentLook
import app.tavren.tracklet.shared.currentPaneLayout
import app.tavren.tracklet.shared.here
import app.tavren.tracklet.shared.openFound
import app.tavren.tracklet.shared.pinnedProject
import app.tavren.tracklet.shared.railTabs
import app.tavren.tracklet.shared.rememberKeptSidebarMemory
import app.tavren.tracklet.shared.rememberTabEntries
import app.tavren.tracklet.shared.rememberTabStack
import app.tavren.tracklet.shared.show
import app.tavren.tracklet.shared.sidebarFacts
import app.tavren.tracklet.shared.splits
import app.tavren.tracklet.shared.unreadNotices

/**
 * Android's frame around the tabs: on a phone a floating bar drawn solid (places and switcher in a
 * capsule, search in its own circle), on a wider window a rail or the sidebar beside the page
 * ([WideFrame]); the switcher as a Material bottom sheet, and the new issue sheet over everything.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainShell() {
    var tab by rememberSaveable { mutableStateOf(AppTab.MyIssues) }
    var composing by rememberSaveable { mutableStateOf(false) }
    var switching by rememberSaveable { mutableStateOf(false) }
    var settings by rememberSaveable { mutableStateOf(false) }
    var palette by rememberSaveable { mutableStateOf(false) }
    // Every tab keeps its own stack and screens.
    val stacks = AppTab.entries.map { rememberTabStack(it) }
    val entries = stacks.map { stack -> rememberTabEntries(stack, onCompose = { composing = true }) }
    FollowPageLinks(stacks[AppTab.MyIssues.ordinal]) {
        tab = AppTab.MyIssues
        composing = false
        switching = false
        settings = false
    }
    // Something shared with the app is for the new issue sheet.
    FollowShares {
        switching = false
        settings = false
        composing = true
    }
    val choose = { chosen: AppTab ->
        if (chosen == tab) stacks[chosen.ordinal].popToRoot() else tab = chosen
    }
    val switcher: @Composable () -> Unit = {
        SwitcherMenu(
            tab,
            onChoose = {
                switching = false
                choose(it)
            },
            onSettings = {
                switching = false
                settings = true
            }
        )
    }
    val pinned = pinnedProject()
    // The project the bar showed was unpinned: its place is the favorites' again.
    LaunchedEffect(pinned) {
        if (tab == AppTab.Pinned && pinned != null && pinned.projectId == null) tab = AppTab.Favorites
    }

    // An issue's page takes the whole screen, and so does a card of choices.
    val covers = remember { Covers() }
    val showsBar = stacks[tab.ordinal].showsBar
    val showBar = showsBar && !covers.covered
    // The list keeps its room for the bar while a card is over it.
    val barHeight = if (showsBar) FloatingBarHeight else 0.dp
    val unread = unreadNotices()
    // A phone keeps its floating bar; a wider window has a rail, then the desktop's sidebar.
    val layout = currentPaneLayout()
    val navigation = layout.navigation

    // A keyboard's keys for the places, and for the page in front that has none of its own.
    val pageKeys = remember { PageKeys() }
    val sequencer = remember { KeySequencer(Shortcuts.all.filter { it.command in shellCommands }) }
    val back = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
    val system = rememberShortcutsHelper()
    var helping by rememberSaveable { mutableStateOf(false) }
    // A wide window lists the keys in a card of its own; a phone with a keyboard asks the system.
    val help: () -> Unit = { if (navigation == Navigation.Bar) system() else helping = true }
    val keys = Modifier.shellKeys(
        sequencer,
        if (pageKeys.listening) PAGE_SCOPES else SHELL_SCOPES
    ) { command ->
        val place = PLACES[command]
        when {
            // A sheet lies over everything: the keys are its own.
            composing || switching || settings || palette || helping -> false

            // The palette is a wide window's; a phone has its search.
            command == Command.OpenPalette -> (navigation != Navigation.Bar).also { palette = it }

            pageKeys.run(command) -> true

            place != null -> true.also { choose(place) }

            command == Command.CreateIssue -> true.also { composing = true }

            command == Command.OpenSettings -> true.also { settings = true }

            command == Command.OpenHelp -> true.also { help() }

            command == Command.GoBack && back != null -> true.also { back.onBackPressed() }

            else -> false
        }
    }

    CompositionLocalProvider(LocalShortcutsSheet provides help.takeIf { navigation != Navigation.Bar }) {
        Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas).then(keys)) {
            // A sheet covers all this: a screen reader must not walk what cannot be seen.
            Box(if (composing || settings || palette) Modifier.semantics { hideFromAccessibility() } else Modifier) {
                if (navigation == Navigation.Bar) {
                    CompositionLocalProvider(
                        LocalFloatingBarHeight provides barHeight,
                        LocalCovers provides covers,
                        LocalPageKeys provides pageKeys
                    ) {
                        TabDisplay(stacks[tab.ordinal], entries[tab.ordinal], Modifier.fillMaxSize())
                    }
                    AnimatedVisibility(
                        visible = showBar,
                        modifier = Modifier.align(Alignment.BottomCenter),
                        enter = rises,
                        exit = sinks
                    ) {
                        FloatingBar(
                            places = barTabs(pinned?.projectId != null),
                            selected = tab,
                            unread = unread,
                            onSelect = choose,
                            onSwitch = { switching = true }
                        )
                    }
                } else {
                    // The places stay beside every page, an issue's included.
                    val actions = FrameActions(
                        onPlace = choose,
                        onFavorite = {
                            tab = AppTab.Favorites
                            stacks[AppTab.Favorites.ordinal].show(it)
                        },
                        onTeam = {
                            tab = AppTab.Teams
                            stacks[AppTab.Teams.ordinal].show(Favorite(FavoriteKind.Team, it.id, it.name))
                        },
                        onCompose = { composing = true },
                        onSwitch = { switching = true }
                    )
                    val here = stacks[tab.ordinal].here()
                    val sidebarMemory = rememberKeptSidebarMemory()
                    WideFrame(
                        navigation,
                        side = {
                            if (navigation == Navigation.Sidebar) {
                                CompositionLocalProvider(LocalSidebarMemory provides sidebarMemory) {
                                    Sidebar(sidebarFacts(), here, actions)
                                }
                            } else {
                                NavRail(railTabs(pinned?.projectId != null), here, unread, actions)
                            }
                        }
                    ) {
                        CompositionLocalProvider(
                            LocalCovers provides covers,
                            LocalNotifications provides { choose(AppTab.Inbox) },
                            LocalPropertiesRail provides layout.propertiesRail,
                            LocalPageKeys provides pageKeys
                        ) {
                            TabDisplay(
                                stacks[tab.ordinal],
                                entries[tab.ordinal],
                                Modifier.fillMaxSize(),
                                split = layout.splits(tab)
                            )
                        }
                    }
                }
            }
            if (palette) {
                val stack = stacks[tab.ordinal]
                val here = stack.here()
                CommandPalette(
                    currentLook(),
                    issueId = here.id.takeIf { here.kind == FavoriteKind.Issue && pageKeys.listening },
                    onChoose = { chosen ->
                        when (chosen) {
                            is PaletteTarget.Run -> {
                                val place = PLACES[chosen.command]
                                when (chosen.command) {
                                    Command.CreateIssue -> composing = true
                                    Command.OpenSettings -> settings = true
                                    Command.OpenHelp -> help()
                                    else -> if (place != null) choose(place) else pageKeys.run(chosen.command)
                                }
                            }

                            is PaletteTarget.Open -> {
                                val target = chosen.target
                                val place = FOUND_PLACES[target.kind]
                                if (place == null) {
                                    stack.openFound(target)
                                } else {
                                    tab = place
                                    stacks[place.ordinal].show(target)
                                }
                            }
                        }
                    },
                    onClose = { palette = false }
                )
            }
            if (switching) {
                if (navigation == Navigation.Bar) {
                    ModalBottomSheet(
                        onDismissRequest = { switching = false },
                        // Every place is in view at once: half a sheet would hide the last ones.
                        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
                        containerColor = Tracklet.colors.popover
                    ) {
                        Column(Modifier.verticalScroll(rememberScrollState())) { switcher() }
                    }
                } else {
                    // A wide window's opens under the workspace's name, at the top of the sidebar.
                    val density = LocalDensity.current
                    CompositionLocalProvider(LocalLook provides currentLook()) {
                        PopoverFrame(
                            "Workspace",
                            onClose = { switching = false },
                            at = with(density) { Offset(12.dp.toPx(), 52.dp.toPx()) },
                            width = 300.dp
                        ) {
                            Column(Modifier.heightIn(max = 560.dp).verticalScroll(rememberScrollState())) { switcher() }
                        }
                    }
                }
            }
            AnimatedVisibility(visible = settings, enter = rises, exit = sinks) {
                SettingsSheet(onClose = { settings = false })
            }
            if (navigation == Navigation.Bar) {
                AnimatedVisibility(visible = composing, enter = rises, exit = sinks) {
                    Box(backShrinks { composing = false }) {
                        NewIssueSheet(onClose = { composing = false })
                    }
                }
            } else if (helping) {
                CompositionLocalProvider(LocalLook provides currentLook()) { ShortcutsSheet { helping = false } }
            }
            if (navigation != Navigation.Bar && composing) {
                // A wide window's is a modal in the middle, as the desktop's is. A press beside it keeps what
                // was typed: only the cross and Escape close it.
                CompositionLocalProvider(LocalLook provides currentLook()) {
                    ModalCard("New issue", {
                        composing = false
                    }, width = 720.dp, height = 560.dp, scrimCloses = false) {
                        NewIssueSheet(onClose = { composing = false }, underStatusBar = false)
                    }
                }
            }
        }
    }
}

/** The places the `g` keys go to, as on the desktop. */
private val PLACES = mapOf(
    Command.GoInbox to AppTab.Inbox,
    Command.GoMyIssues to AppTab.MyIssues,
    Command.GoTeam to AppTab.Teams,
    Command.GoProjects to AppTab.Projects,
    Command.GoViews to AppTab.Views,
    Command.GoCycles to AppTab.Cycles,
    Command.GoInitiatives to AppTab.Initiatives,
    Command.OpenSearch to AppTab.Search
)

/** Where the palette opens a project, a view or a team; an issue opens in the tab in front. */
private val FOUND_PLACES = mapOf(
    FavoriteKind.Project to AppTab.Projects,
    FavoriteKind.View to AppTab.Views,
    FavoriteKind.Team to AppTab.Teams
)

/** What the shell answers from a keyboard, an issue page's keys included. */
private val shellCommands: Set<Command> = PLACES.keys + setOf(
    Command.OpenPalette,
    Command.CreateIssue,
    Command.OpenSettings,
    Command.OpenHelp,
    Command.GoBack,
    Command.CloseIssue,
    Command.PickStatus,
    Command.PickAssignee,
    Command.PickPriority,
    Command.PickLabel,
    Command.PickDue,
    Command.PickEstimate,
    Command.AddRelation,
    Command.AddSubIssue
)

private val SHELL_SCOPES = listOf(Scope.List, Scope.App, Scope.Global)
private val PAGE_SCOPES = listOf(Scope.Issue, Scope.App, Scope.Global, Scope.List)
