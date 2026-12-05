/**
 * How a window of a given width is laid out, the same on Android and the iPad (plan of TRK-214,
 * "Breakpoints"). The widths are Google's window size classes, in dp or points; the panes' widths
 * are the desktop app's. Quentin's decision: a laptop (Googlebook, Android desktop windowing with a
 * mouse or trackpad) works as the desktop app does, the issue's page in place of its list and only
 * the inbox split; a tablet, the iPad included, shows the list and the issue side by side.
 */
package app.tavren.tracklet.presentation.layout

import app.tavren.tracklet.presentation.generated.LayoutTokens

/** Google's window width classes. */
enum class WidthClass {
    Compact,
    Medium,
    Expanded,
    Large,
    ExtraLarge;

    companion object {
        fun of(width: Float): WidthClass = when {
            width < LayoutTokens.MEDIUM -> Compact
            width < LayoutTokens.EXPANDED -> Medium
            width < LayoutTokens.LARGE -> Expanded
            width < LayoutTokens.EXTRA_LARGE -> Large
            else -> ExtraLarge
        }
    }
}

/** What kind of device the window is on, which only matters once it is wide. */
enum class FormFactor {
    /** A phone, or a tablet with touch alone. */
    Touch,

    /** A laptop or a desktop: Android desktop windowing, or a precise pointer in use. Never the iPad. */
    Laptop
}

/** The layout mode the apps switch on. */
enum class LayoutMode {
    /** Under 600: today's phone layout, the bar at the bottom. */
    Phone,

    /** 600 to 839: a rail of places, one pane at a time. */
    Single,

    /** A wide tablet: the list and the issue side by side. */
    Split,

    /** A wide laptop: as the desktop app, the issue's page in place of its list, the inbox split. */
    Desktop
}

/** How the places are offered. */
enum class Navigation { Bar, Rail, Sidebar }

/** Everything a window's frame decides from its size. */
data class PaneLayout(
    val mode: LayoutMode,
    val navigation: Navigation,
    /** An issue opens beside its list rather than over it. */
    val issueBesideList: Boolean,
    /** The inbox shows the notification beside its list. */
    val inboxSplit: Boolean,
    /** The issue's page has its properties in a rail beside the text, as on the desktop. */
    val propertiesRail: Boolean,
    /** The list's width when something stands beside it. */
    val listWidth: Float
)

/** The layout of a window `width` wide (dp on Android, points on the iPad) on `form`. */
fun paneLayout(width: Float, form: FormFactor): PaneLayout {
    val size = WidthClass.of(width)
    val mode = when (size) {
        WidthClass.Compact -> LayoutMode.Phone
        WidthClass.Medium -> LayoutMode.Single
        else -> if (form == FormFactor.Laptop) LayoutMode.Desktop else LayoutMode.Split
    }
    return PaneLayout(
        mode = mode,
        navigation = when (size) {
            WidthClass.Compact -> Navigation.Bar
            WidthClass.Medium, WidthClass.Expanded -> Navigation.Rail
            else -> Navigation.Sidebar
        },
        issueBesideList = mode == LayoutMode.Split,
        inboxSplit = mode == LayoutMode.Split || mode == LayoutMode.Desktop,
        propertiesRail = size == WidthClass.ExtraLarge,
        listWidth = LayoutTokens.LIST_WIDTH
    )
}
