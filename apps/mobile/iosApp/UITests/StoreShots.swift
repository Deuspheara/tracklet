/// The raw pictures of the App Store listing (`apps/mobile/store/listing.md`, "Screenshots"):
/// the screens in the listing's order, from a development server with the made-up data of
/// `apps/mobile/store/seed_store.py`, driven by `apps/mobile/store/capture.sh`.
/// `STORE_PHASE=online` takes the first four; `offline`, run with the server stopped, the fifth.
/// Each picture is the whole screen, written to `SHOTS_DIR`.

import XCTest

@MainActor
final class StoreShots: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() async throws {
        continueAfterFailure = false
    }

    func testStoreScreens() throws {
        let env = ProcessInfo.processInfo.environment
        // Only for capture.sh: the other UI test runs (the audit) pass over it.
        guard let directory = env["SHOTS_DIR"] else { throw XCTSkip("SHOTS_DIR is not set") }
        app = XCUIApplication()
        app.launch()
        try signIn(env["STORE_EMAIL"] ?? "camille@exemple.test", directory: directory)

        if env["STORE_PHASE"] == "offline" {
            open("BTQ-3")
            // Without the server the page comes from what the phone kept, after the request fails.
            let field = app.textFields["Comment"]
            if !field.waitForExistence(timeout: 30) { try shot("failed", in: directory) }
            XCTAssertTrue(field.exists, "the comment bar (see failed.png)")
            // An iPad may need a second touch before the field takes the keyboard.
            for _ in 0..<3 where !focused(field) {
                // Above its middle: the bottom edge of an iPad's screen belongs to the system.
                field.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.1)).tap()
                settle()
            }
            if !focused(field) { try shot("failed", in: directory) }
            field.typeText("Je relis ça dans le train et je corrige la couleur des totaux.")
            app.buttons["Send comment"].tap()
            XCTAssertTrue(app.staticTexts["Not sent"].waitForExistence(timeout: 10), "the comment waits")
            // Opened again, without the keyboard, the comment is seen waiting.
            back()
            open("BTQ-3")
            let waiting = app.staticTexts["Not sent"]
            XCTAssertTrue(waiting.waitForExistence(timeout: 30), "still waiting")
            // On a short screen (an iPhone Duo folded) the comment sits under the comment bar.
            if waiting.frame.maxY > app.windows.firstMatch.frame.height * 0.75 {
                app.swipeUp()
            }
            settle()
            try shot("5", in: directory)
            return
        }

        tab("My issues")
        tab("My issues")
        XCTAssertTrue(row("BTQ-1").waitForExistence(timeout: 20))
        settle()
        try shot("1", in: directory)

        open("BTQ-1")
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 10))
        settle()
        try shot("2", in: directory)
        back()

        // Opened once here, so that the phone keeps it for the offline picture.
        open("BTQ-3")
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 10))
        back()

        tab("Inbox")
        XCTAssertTrue(app.staticTexts["Inbox"].waitForExistence(timeout: 10) || title("Inbox").exists)
        settle()
        try shot("3", in: directory)

        tab("My issues")
        open("BTQ-7")
        // The branches card, and the edits of the description under it, on the first screen.
        XCTAssertTrue(app.staticTexts["Branches"].waitForExistence(timeout: 10))
        settle()
        try shot("4", in: directory)
        // The app opens where it was left: the offline pass starts from the list.
        back()
        XCTAssertTrue(row("BTQ-3").waitForExistence(timeout: 10))
    }

    private func signIn(_ email: String, directory: String) throws {
        let start = app.buttons["Get started"]
        let tabs = tabButton("Inbox")
        if !start.waitForExistence(timeout: 8) {
            app.backToTheTabs()
            XCTAssertTrue(tabs.waitForExistence(timeout: 15), "the tabs are shown")
            return
        }
        start.tap()
        let address = app.textFields["Email address"]
        XCTAssertTrue(address.waitForExistence(timeout: 10))
        address.tap()
        address.typeText(email)
        app.buttons["Sign in without a code"].firstMatch.tap()
        if !tabs.waitForExistence(timeout: 30) { try shot("failed", in: directory) }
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

    /// The back button: in the navigation bar, or in the side bar of an iPhone Duo's screen. On an
    /// iPad the list stays beside the issue and there is none: a bar's first button is then another
    /// (the "+" of a new issue, whose sheet took the next touch: TRK-238).
    private func back() {
        let bar = app.navigationBars.buttons["BackButton"].firstMatch
        if bar.exists { return bar.tap() }
        let side = app.buttons["BackButton"].firstMatch
        if side.exists { side.tap() }
    }

    /// A screen's title: in its navigation bar, or as plain text where there is none.
    private func title(_ name: String) -> XCUIElement {
        app.navigationBars[name].exists ? app.navigationBars[name] : app.staticTexts[name].firstMatch
    }

    /// A tab: in the tab bar of a phone, at the top of an iPad.
    private func tabButton(_ name: String) -> XCUIElement {
        app.tabBars.buttons[name].exists ? app.tabBars.buttons[name] : app.buttons[name].firstMatch
    }

    private func tab(_ name: String) {
        let button = tabButton(name)
        XCTAssertTrue(button.waitForExistence(timeout: 10), name)
        button.tap()
    }

    private func focused(_ element: XCUIElement) -> Bool {
        (element.value(forKey: "hasKeyboardFocus") as? Bool) ?? false
    }

    /// Long enough for scrolling and fading to end, and for the keyboard to go.
    private func settle() {
        Thread.sleep(forTimeInterval: 2)
    }

    private func shot(_ name: String, in directory: String) throws {
        let file = URL(fileURLWithPath: directory).appendingPathComponent("\(name).png")
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }
}
