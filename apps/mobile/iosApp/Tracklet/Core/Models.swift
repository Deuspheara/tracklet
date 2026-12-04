/// The shared types as SwiftUI takes them: lists, colours and days.

@preconcurrency import Shared
import SwiftUI

// The shared types as SwiftUI lists them. Two of their names are also SwiftUI's.
typealias IssueLabel = Shared.Label
typealias RelatedIssue = Shared.IssueLink

extension IssueRowState: @retroactive Identifiable {}
extension Issue: @retroactive Identifiable {}
extension IssueLabel: @retroactive Identifiable {}
extension Person: @retroactive Identifiable {}
extension Team: @retroactive Identifiable {}
extension Project: @retroactive Identifiable {}
extension Comment: @retroactive Identifiable {}
extension Relation: @retroactive Identifiable {}
extension Attachment: @retroactive Identifiable {}
extension CodeLink: @retroactive Identifiable {}
extension IssueBranch: @retroactive Identifiable {}
extension Activity: @retroactive Identifiable {}
extension ProjectUpdate: @retroactive Identifiable {}
extension Device: @retroactive Identifiable {}
extension WorkspaceRef: @retroactive Identifiable {}
extension WorkflowState: @retroactive Identifiable {}

extension IssueSection: @retroactive Identifiable {
    public var id: String { key }
}

extension PropertyOption: @retroactive Identifiable {
    public var id: String { key }
}

extension DraftFile: @retroactive Identifiable {}

/// What shows when there is a failure to tell of.
extension Failure {
    var words: String { FailuresKt.message(self) }
}

/// `#rrggbb` as the server writes it; grey for anything else.
extension Color {
    init(server hex: String) {
        let digits = hex.hasPrefix("#") ? String(hex.dropFirst()) : hex
        if digits.count == 6, let value = UInt32(digits, radix: 16) {
            self.init(argb: 0xFF00_0000 | value)
        } else {
            self.init(.gray)
        }
    }

    init(argb: UInt32) {
        self.init(uiColor: UIColor(argb: argb))
    }

    init(light: UInt32, dark: UInt32) {
        self.init(uiColor: UIColor { traits in
            UIColor(argb: traits.userInterfaceStyle == .dark ? dark : light)
        })
    }
}

extension UIColor {
    convenience init(argb: UInt32) {
        self.init(
            red: CGFloat((argb >> 16) & 0xFF) / 255,
            green: CGFloat((argb >> 8) & 0xFF) / 255,
            blue: CGFloat(argb & 0xFF) / 255,
            alpha: CGFloat((argb >> 24) & 0xFF) / 255
        )
    }
}

/// Days as the server counts them, since 1970-01-01, to and from the calendar's dates.
enum Days {
    private static var utc: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC")!
        return calendar
    }

    /// The day `date` is where the phone is.
    static func of(_ date: Date) -> Int64 {
        let parts = Calendar.current.dateComponents([.year, .month, .day], from: date)
        guard let midnight = utc.date(from: parts) else { return 0 }
        return Int64((midnight.timeIntervalSince1970 / 86400).rounded(.down))
    }

    /// Noon of that day where the phone is, as a date picker shows it.
    static func date(_ day: Int64) -> Date {
        let parts = utc.dateComponents([.year, .month, .day], from: Date(timeIntervalSince1970: Double(day) * 86400))
        var local = DateComponents()
        local.year = parts.year
        local.month = parts.month
        local.day = parts.day
        local.hour = 12
        return Calendar.current.date(from: local) ?? Date()
    }
}
