// Generated from crates/desktop and crates/ui by apps/mobile/scripts/gen_design.py. Do not edit.
import CoreGraphics

/// Where a window's layout changes (Google's window size classes) and the panes' widths (the desktop app's), in points.
enum LayoutTokens {
    static let medium: CGFloat = 600
    static let expanded: CGFloat = 840
    static let large: CGFloat = 1200
    static let extraLarge: CGFloat = 1600
    static let mediumHeight: CGFloat = 480
    static let sidebarMin: CGFloat = 200
    static let sidebarWidth: CGFloat = 244
    static let sidebarMax: CGFloat = 360
    static let railMin: CGFloat = 220
    static let railWidth: CGFloat = 244
    static let railMax: CGFloat = 440
    static let listWidth: CGFloat = 400
    static let contentMax: CGFloat = 760
    static let paletteWidth: CGFloat = 720
}
