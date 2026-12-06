/// Pictures of the shell on the device it runs on (TRK-220): the iPad's sidebar, its list and
/// detail side by side, the properties rail and the narrow window; on a phone, the same steps,
/// to show that its screens did not change. Driven like `StoreShots`, against a development
/// server with the data of `apps/mobile/store/seed_store.py`; `SHOTS_DIR` says where the pictures
/// go, and without it the test is skipped.

import XCTest

@MainActor
final class LargeScreens: XCTestCase {
    private var app: XCUIApplication!
    private var directory = ""

    override func setUp() async throws {
        continueAfterFailure = false
    }

    func testShell() throws {
        let env = ProcessInfo.processInfo.environment
        guard let directory = env["SHOTS_DIR"] else { throw XCTSkip("SHOTS_DIR is not set") }
        self.directory = directory
        let pad = UIDevice.current.userInterfaceIdiom == .pad
        XCUIDevice.shared.orientation = pad ? .landscapeLeft : .portrait
        app = XCUIApplication()
        app.launch()
        try signIn(env["STORE_EMAIL"] ?? "camille@exemple.test")

        place("My issues")
        XCTAssertTrue(row("BTQ-1").waitForExistence(timeout: 20), "the list")
        try shot("1-my-issues")

        open("BTQ-1")
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 15), "the issue")
        try shot("2-issue")
        if pad {
            // A favorite, for the sidebar's Favorites: the star of the issue's bar.
            let star = app.buttons["Favorite"].firstMatch
            if star.waitForExistence(timeout: 5) { star.tap() }
            settle()
            try shot("2-issue-favorite")
            // The command palette, from the sidebar's search button.
            let palette = app.buttons["Command palette"].firstMatch
            if palette.waitForExistence(timeout: 5) {
                palette.tap()
                settle()
                try shot("8-palette")
                app.typeText("panier")
                settle()
                try shot("9-palette-search")
                app.typeKey(XCUIKeyboardKey.escape, modifierFlags: [])
                settle()
                // Without a hardware keyboard, a tap beside the panel closes it.
                if app.textFields["Type a command or search…"].exists {
                    app.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.97)).tap()
                    settle()
                }
            }
            // Without the sidebar the issue has room for its properties rail.
            if toggleSidebar() {
                settle()
                try shot("3-issue-rail")
                _ = toggleSidebar()
                settle()
            }
        } else {
            back()
        }

        place("Inbox")
        settle()
        try shot("4-inbox")
        if pad {
            // A notification about an issue (the sidebar's rows are cells too).
            let first = row("BTQ-2")
            if first.waitForExistence(timeout: 10) {
                first.tap()
                settle()
                try shot("5-inbox-notice")
            }
            place("Projects")
            let project = row("Paiement en un clic")
            if project.waitForExistence(timeout: 15) {
                project.tap()
                settle()
                try shot("6-project")
            }
            // Portrait: on a small iPad the two panes become one stack.
            XCUIDevice.shared.orientation = .portrait
            place("My issues")
            settle()
            try shot("7-portrait")
            XCUIDevice.shared.orientation = .landscapeLeft
            settle()
        }
    }

    private func signIn(_ email: String) throws {
        let start = app.buttons["Get started"]
        if !start.waitForExistence(timeout: 8) {
            XCTAssertTrue(placeButton("My issues").waitForExistence(timeout: 20), "signed in already")
            return
        }
        start.tap()
        let address = app.textFields["Email address"]
        XCTAssertTrue(address.waitForExistence(timeout: 10))
        address.tap()
        address.typeText(email)
        app.buttons["Sign in without a code"].firstMatch.tap()
        let signedIn = placeButton("My issues").waitForExistence(timeout: 30)
        if !signedIn { try shot("failed") }
        XCTAssertTrue(signedIn, "signed in (see failed.png)")
        let notNow = app.buttons["Not now"]
        if notNow.waitForExistence(timeout: 3) { notNow.tap() }
    }

    /// A place: a tab of the phone's bar, or a row of the iPad's sidebar or its tab bar.
    private func placeButton(_ name: String) -> XCUIElement {
        for candidate in [app.tabBars.buttons[name], app.cells[name], app.buttons[name]] where candidate.exists {
            return candidate.firstMatch
        }
        return app.descendants(matching: .any)[name].firstMatch
    }

    private func place(_ name: String) {
        let button = placeButton(name)
        XCTAssertTrue(button.waitForExistence(timeout: 10), name)
        button.tap()
    }

    private func row(_ key: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label CONTAINS %@", key)).firstMatch
    }

    private func open(_ key: String) {
        let found = row(key)
        XCTAssertTrue(found.waitForExistence(timeout: 15), key)
        found.tap()
    }

    /// Only a back button: on an iPad a bar's first button may be the "+" of a new issue.
    private func back() {
        let bar = app.navigationBars.buttons["BackButton"].firstMatch
        if bar.exists { bar.tap() }
        settle()
    }

    /// The system's button that shows or hides the sidebar.
    private func toggleSidebar() -> Bool {
        let button = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'sidebar'")).firstMatch
        guard button.exists else { return false }
        button.tap()
        return true
    }

    private func settle() {
        Thread.sleep(forTimeInterval: 2)
    }

    private func shot(_ name: String) throws {
        settle()
        let file = URL(fileURLWithPath: directory).appendingPathComponent("\(name).png")
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }
}
