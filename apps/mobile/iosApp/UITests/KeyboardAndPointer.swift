/// The iPad with a keyboard and a pointer (TRK-221): the registry's keys on a list and an issue,
/// `g i`, the shortcuts sheet from `?` and from the menu bar's ⌘/, picking rows with the keyboard
/// and with Shift and Command clicks, the shared menu on a right click, and a row under the pointer.
/// On a phone, the same screens are only pictured, to show that they did not change. Driven like
/// `StoreShots`, against a development server with the data of `apps/mobile/store/seed_store.py`;
/// `SHOTS_DIR` says where the pictures go, and without it the test is skipped. Escape is not
/// pressed: the simulator does not hand a typed Escape to the app (no key command, SwiftUI or UIKit,
/// sees it), so what it does is checked by the shared tests (`pick(PickKey.Clear)`, `CloseIssue`).

import XCTest

@MainActor
final class KeyboardAndPointer: XCTestCase {
    private var app: XCUIApplication!
    private var directory = ""

    override func setUp() async throws {
        continueAfterFailure = false
    }

    func testKeyboardAndPointer() throws {
        let env = ProcessInfo.processInfo.environment
        guard let directory = env["SHOTS_DIR"] else { throw XCTSkip("SHOTS_DIR is not set") }
        self.directory = directory
        let pad = UIDevice.current.userInterfaceIdiom == .pad
        XCUIDevice.shared.orientation = pad ? .landscapeLeft : .portrait
        app = XCUIApplication()
        app.launch()
        try signIn(env["STORE_EMAIL"] ?? "camille@exemple.test")

        tab("My issues")
        XCTAssertTrue(row("BTQ-1").waitForExistence(timeout: 20), "the list")
        settle()
        try shot("1-list")

        guard pad else {
            row("BTQ-1").press(forDuration: 1.2)
            settle()
            try shot("2-menu")
            // The phone's own menu, as before: its first entry opens the issue.
            app.buttons["Open issue"].firstMatch.tap()
            XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 15), "the issue")
            settle()
            try shot("3-issue")
            back()
            tab("Inbox")
            settle()
            try shot("4-inbox")
            return
        }

        // The shared menu, on a right click.
        row("BTQ-1").rightClick()
        XCTAssertTrue(app.buttons["Assign to me"].waitForExistence(timeout: 5), "the desktop's menu")
        try shot("2-menu")
        dismissMenu()

        // The keyboard's row, then picking with it.
        key("j")
        key("j")
        settle()
        try shot("3-cursor")
        key("x")
        key(XCUIKeyboardKey.downArrow.rawValue, .shift)
        settle()
        XCTAssertGreaterThanOrEqual(picked(), 2, "x and Shift-↓ pick two rows")
        try shot("4-picked")

        // Shift and Command with a click pick; a plain click opens.
        row("BTQ-1").tap()
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 15), "a plain click opens")
        XCTAssertTrue(row("BTQ-3").waitForExistence(timeout: 10), "the list beside the issue")
        XCUIElement.perform(withKeyModifiers: .command) { row("BTQ-1").tap() }
        settle()
        XCTAssertTrue(row("BTQ-1").isSelected, "Command-click picks")
        XCUIElement.perform(withKeyModifiers: .shift) { row("BTQ-3").tap() }
        settle()
        XCTAssertTrue(row("BTQ-1").isSelected && row("BTQ-3").isSelected, "Shift-click picks a range")
        try shot("5-clicked")
        row("BTQ-2").hover()
        settle()
        try shot("6-hover")

        // A property's key opens its sheet.
        key("j")
        key("s")
        XCTAssertTrue(app.navigationBars["Status"].waitForExistence(timeout: 5), "s opens Status")
        try shot("7-status")
        app.navigationBars["Status"].buttons["Close"].tap()
        settle()

        // Enter opens the keyboard's row; its page has the same keys.
        key(XCUIKeyboardKey.return.rawValue)
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 15), "Enter opens")
        settle()
        key("p")
        XCTAssertTrue(app.navigationBars["Priority"].waitForExistence(timeout: 5), "p on the issue")
        try shot("8-issue-priority")
        app.navigationBars["Priority"].buttons["Close"].tap()
        settle()

        // The shortcuts: `?`, and ⌘/ from the menu bar.
        XCTAssertTrue(row("BTQ-1").waitForExistence(timeout: 10))
        key("?", .shift)
        XCTAssertTrue(app.navigationBars["Keyboard shortcuts"].waitForExistence(timeout: 5), "? opens the sheet")
        try shot("9-shortcuts")
        app.navigationBars["Keyboard shortcuts"].buttons["Close"].tap()
        settle()
        key("/", .command)
        XCTAssertTrue(app.navigationBars["Keyboard shortcuts"].waitForExistence(timeout: 5), "⌘/ opens the sheet")
        app.navigationBars["Keyboard shortcuts"].buttons["Close"].tap()
        settle()

        // A sequence.
        key("g")
        key("i")
        settle()
        key("j")
        settle()
        try shot("10-inbox")

        // The shell's command palette, from the menu bar's ⌘K.
        key("k", .command)
        settle()
        try shot("11-palette")
    }

    private func key(_ key: String, _ modifiers: XCUIElement.KeyModifierFlags = []) {
        app.typeKey(key, modifierFlags: modifiers)
        Thread.sleep(forTimeInterval: 0.3)
    }

    /// How many rows are picked.
    private func picked() -> Int {
        app.buttons.allElementsBoundByIndex.filter { $0.label.contains("BTQ-") && $0.isSelected }.count
    }

    private func dismissMenu() {
        app.typeKey(XCUIKeyboardKey.escape.rawValue, modifierFlags: [])
        settle()
        if app.buttons["Assign to me"].exists {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.1)).tap()
            settle()
        }
    }

    private func signIn(_ email: String) throws {
        let start = app.buttons["Get started"]
        let tabs = tabButton("Inbox")
        if !start.waitForExistence(timeout: 8) {
            XCTAssertTrue(tabs.waitForExistence(timeout: 15), "the tabs are shown")
            return
        }
        start.tap()
        let address = app.textFields["Email address"]
        XCTAssertTrue(address.waitForExistence(timeout: 10))
        address.tap()
        address.typeText(email)
        app.buttons["Sign in without a code"].firstMatch.tap()
        if !tabs.waitForExistence(timeout: 30) { try shot("failed") }
        XCTAssertTrue(tabs.exists, "signed in (see failed.png)")
        let notNow = app.buttons["Not now"]
        if notNow.waitForExistence(timeout: 3) { notNow.tap() }
    }

    /// A row of an issue list, whose name holds the issue's key (the data has fewer than ten).
    private func row(_ key: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label CONTAINS %@", key)).firstMatch
    }

    private func open(_ key: String) {
        let found = row(key)
        XCTAssertTrue(found.waitForExistence(timeout: 15), key)
        found.tap()
    }

    private func back() {
        app.navigationBars.buttons.element(boundBy: 0).tap()
    }

    private func tabButton(_ name: String) -> XCUIElement {
        app.tabBars.buttons[name].exists ? app.tabBars.buttons[name] : app.buttons[name].firstMatch
    }

    private func tab(_ name: String) {
        let button = tabButton(name)
        XCTAssertTrue(button.waitForExistence(timeout: 10), name)
        button.tap()
    }

    private func settle() {
        Thread.sleep(forTimeInterval: 1.5)
    }

    private func shot(_ name: String) throws {
        let file = URL(fileURLWithPath: directory).appendingPathComponent("\(name).png")
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }
}
