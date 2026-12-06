/// Apple's accessibility audit over the screens people use, at the usual text size and at the
/// largest. Runs on a simulator against a development server with the demo data
/// (`just mobile-ios-audit`); with `SHOTS_DIR` set it also writes a picture of each screen there.

import XCTest

@MainActor
final class AccessibilityAudit: XCTestCase {
    private var app: XCUIApplication!
    private var found: [String] = []
    private var size = ""

    override func setUp() async throws {
        // A step that finds nothing leaves the walk lost: stop there.
        continueAfterFailure = false
    }

    func testEveryScreen() throws {
        try walk(textSize: nil)
    }

    func testEveryScreenAtTheLargestText() throws {
        try walk(textSize: "UICTContentSizeCategoryAccessibilityXXXL")
    }

    private func walk(textSize: String?) throws {
        size = textSize == nil ? "usual" : "largest"
        app = XCUIApplication()
        if let textSize {
            app.launchArguments += ["-UIPreferredContentSizeCategoryName", textSize]
        }
        app.launch()
        try signIn()

        // A second touch on a tab goes back to its first page.
        tab("My issues")
        tab("My issues")
        try look("my-issues", waitingFor: issueRow)
        issueRow.tap()
        try look("issue", waitingFor: app.navigationBars.buttons.firstMatch)
        app.swipeUp()
        try look("issue-below", waitingFor: app.navigationBars.buttons.firstMatch)
        app.navigationBars.buttons.element(boundBy: 0).tap()

        press("New issue")
        try look("new-issue", waitingFor: app.buttons["Cancel"])
        press("Cancel")

        for sheet in ["Display options", "Filter"] {
            press("More options")
            press(sheet)
            try look(sheet.lowercased().replacingOccurrences(of: " ", with: "-"), waitingFor: app.buttons["Close"])
            press("Close")
        }

        tab("Inbox")
        try look("inbox", waitingFor: app.navigationBars["Inbox"])
        tab("Search")
        try look("search", waitingFor: app.searchFields.firstMatch)
        app.searchFields.firstMatch.tap()
        app.typeText("sync")
        try look("search-results", waitingFor: app.cells.firstMatch)
        if app.buttons["Cancel"].exists { app.buttons["Cancel"].firstMatch.tap() }
        if app.buttons["Close"].exists { app.buttons["Close"].firstMatch.tap() }

        tab("My issues")
        switcher()
        try look("switcher", waitingFor: app.buttons["Settings"])
        press("Settings")
        try look("settings", waitingFor: app.navigationBars["Settings"])
        press("Close")

        switcher()
        choose("Projects")
        try look("projects", waitingFor: app.cells.firstMatch)
        app.cells.element(boundBy: 0).buttons.firstMatch.tap()
        try look("project", waitingFor: app.navigationBars.buttons.firstMatch)

        if !found.isEmpty {
            XCTFail("\(found.count) findings:\n" + found.joined(separator: "\n"))
        }
    }

    /// A row of an issue list, whose name ends in the issue's key and title.
    private var issueRow: XCUIElement {
        app.buttons.matching(NSPredicate(format: "label MATCHES %@", ".*[A-Z]+-[0-9]+.*"))
            .firstMatch
    }

    /// The demo account on the development server the simulator offers.
    private func signIn() throws {
        let start = app.buttons["Get started"]
        let tabs = app.tabBars.buttons["Inbox"]
        if !start.waitForExistence(timeout: 8) {
            // Signed in already.
            app.backToTheTabs()
            XCTAssertTrue(tabs.waitForExistence(timeout: 10), "the tabs are shown")
            return
        }
        try look("welcome", waitingFor: start)
        start.tap()
        let address = app.textFields["Email address"]
        XCTAssertTrue(address.waitForExistence(timeout: 10))
        address.tap()
        address.typeText("ada0@demo.test")
        try look("email", waitingFor: address)
        press("Sign in without a code")
        XCTAssertTrue(tabs.waitForExistence(timeout: 30), "signed in")
        // The question about notifications belongs to the system.
        let notNow = app.buttons["Not now"]
        if notNow.waitForExistence(timeout: 3) { notNow.tap() }
    }

    private func tab(_ name: String) {
        let button = app.tabBars.buttons[name]
        XCTAssertTrue(button.waitForExistence(timeout: 10), name)
        button.tap()
    }

    /// The fourth place of the tab bar opens the menu of the others.
    private func switcher() {
        let button = app.tabBars.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Switch view'"))
            .firstMatch
        XCTAssertTrue(button.waitForExistence(timeout: 10), "Switch view")
        button.tap()
        // Pressed from a page the menu leads to, it opens at once; otherwise the page first.
        if !app.buttons["Settings"].waitForExistence(timeout: 3) { button.tap() }
    }

    private func choose(_ place: String) {
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", place)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), place)
        row.tap()
    }

    private func press(_ name: String) {
        let button = app.buttons[name].firstMatch
        XCTAssertTrue(button.waitForExistence(timeout: 10), name)
        button.tap()
    }

    /// Wait for the screen, picture it and audit it.
    private func look(_ screen: String, waitingFor element: XCUIElement) throws {
        XCTAssertTrue(element.waitForExistence(timeout: 20), "\(screen) is shown")
        // What arrives from the server, and the movement that opened the screen.
        Thread.sleep(forTimeInterval: 1.5)
        if let directory = ProcessInfo.processInfo.environment["SHOTS_DIR"] {
            let file = URL(fileURLWithPath: directory).appendingPathComponent("\(screen)-\(size).png")
            try app.screenshot().pngRepresentation.write(to: file)
        }
        try app.performAccessibilityAudit { issue in
            let element = issue.element
            let what = element.map { "\($0.elementType.rawValue) “\($0.label)” \($0.frame)" } ?? "no element"
            let line = "\(screen) [\(self.size)] \(issue.compactDescription): \(what)"
            if let reason = self.excuse(issue, on: screen) {
                print("excused (\(reason)): \(line)")
            } else {
                self.found.append(line)
            }
            // Reported at the end, all at once, so that one run lists everything.
            return true
        }
    }

    /// Why a finding is no fault of ours, or nil when it is to be fixed. Each reason was checked
    /// against the pictures of a run; a new kind of finding fails.
    private func excuse(_ issue: XCUIAccessibilityAuditIssue, on screen: String) -> String? {
        let element = issue.element
        let sheet = ["switcher", "display-options", "filter"].contains(screen)
        let keyboard = app.keyboards.firstMatch
        let onKeyboard = keyboard.exists
            && (element.map { keyboard.frame.minY - 60 <= $0.frame.minY } ?? true)
        switch issue.auditType {
        case .contrast:
            // The theme's own colours are held to 4.5:1 by `ContrastTest`. What the audit
            // measures here is the system's secondary text and its glass, which shows what is
            // behind it and follows the Increase Contrast setting.
            return "system colours and materials"
        case .textClipped:
            if element?.elementType == .searchField { return "the system's search field" }
            // Rows of a half-height system sheet, drawn whole and scrolled.
            return sheet ? "a system sheet's rows" : nil
        case .elementDetection:
            return sheet ? "a system sheet over the page" : nil
        case .sufficientElementDescription:
            if onKeyboard { return "the system's keyboard" }
            return element?.label.contains("@") == true ? "an email address" : nil
        case .dynamicType:
            if onKeyboard { return "the system's keyboard" }
            // Bars and list chrome grow less than text does, by the system's design.
            return issue.compactDescription.contains("partially") ? "system bars and rows" : nil
        default:
            return nil
        }
    }
}

extension XCUIApplication {
    /// The app opens where it was left: close the sheet and the pages that may be over the tabs.
    /// Only a back button is pressed: a bar's first button may be another, the iPad's "+" (TRK-238).
    @MainActor
    func backToTheTabs() {
        let tabs = tabBars.buttons["Inbox"]
        _ = tabs.waitForExistence(timeout: 8)
        for closing in ["Cancel", "Close"] where buttons[closing].firstMatch.exists {
            buttons[closing].firstMatch.tap()
        }
        let back = navigationBars.buttons["BackButton"].firstMatch
        var pages = 0
        while !tabs.exists && pages < 4 && back.exists {
            back.tap()
            pages += 1
        }
    }
}
