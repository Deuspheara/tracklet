/// A comment being typed stays when the iPad is turned (TRK-223): on a small iPad, portrait is one
/// stack and landscape two panes, and a window resized across that width does the same. Driven like
/// `StoreShots`, against a development server with the data of `apps/mobile/store/seed_store.py`;
/// `SHOTS_DIR` says where the pictures go, and without it the test is skipped.

import XCTest

@MainActor
final class Resizing: XCTestCase {
    private var app: XCUIApplication!
    private var directory = ""

    override func setUp() async throws {
        continueAfterFailure = false
    }

    func testTypedCommentStays() throws {
        let env = ProcessInfo.processInfo.environment
        guard let directory = env["SHOTS_DIR"] else { throw XCTSkip("SHOTS_DIR is not set") }
        guard UIDevice.current.userInterfaceIdiom == .pad else { throw XCTSkip("an iPad's check") }
        self.directory = directory
        XCUIDevice.shared.orientation = .portrait
        app = XCUIApplication()
        app.launch()
        try signIn(env["STORE_EMAIL"] ?? "camille@exemple.test")

        let mine = app.descendants(matching: .any)["My issues"].firstMatch
        XCTAssertTrue(mine.waitForExistence(timeout: 20), "the sidebar")
        mine.tap()
        let row = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "BTQ-1")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the list")
        row.tap()
        XCTAssertTrue(app.staticTexts["Activity"].waitForExistence(timeout: 15), "the issue")
        let field = comment()
        XCTAssertTrue(field.waitForExistence(timeout: 10), "the comment field")
        // Above its middle: the bottom edge of an iPad's screen belongs to the system.
        for _ in 0..<3 where !focused(field) {
            field.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.1)).tap()
            Thread.sleep(forTimeInterval: 2)
        }
        field.typeText("brouillon")
        try holds("1-portrait")

        XCUIDevice.shared.orientation = .landscapeLeft
        try holds("2-landscape")
        XCUIDevice.shared.orientation = .portrait
        try holds("3-portrait-again")
    }

    /// The comment bar's field, by its words when empty or by what was typed in it.
    private func comment() -> XCUIElement {
        let words = NSPredicate(format: "placeholderValue == 'Comment' OR value CONTAINS 'brouillon'")
        let area = app.textViews.matching(words).firstMatch
        return area.exists ? area : app.textFields.matching(words).firstMatch
    }

    private func focused(_ field: XCUIElement) -> Bool {
        field.value(forKey: "hasKeyboardFocus") as? Bool ?? false
    }

    private func holds(_ name: String) throws {
        Thread.sleep(forTimeInterval: 3)
        try shot(name)
        XCTAssertTrue(app.staticTexts["Activity"].exists, "\(name): the issue")
        XCTAssertEqual(comment().value as? String, "brouillon", "\(name): the typed comment")
    }

    private func signIn(_ email: String) throws {
        let start = app.buttons["Get started"]
        if !start.waitForExistence(timeout: 8) { return }
        start.tap()
        let address = app.textFields["Email address"]
        XCTAssertTrue(address.waitForExistence(timeout: 10))
        address.tap()
        address.typeText(email)
        app.buttons["Sign in without a code"].firstMatch.tap()
        let notNow = app.buttons["Not now"]
        if notNow.waitForExistence(timeout: 15) { notNow.tap() }
    }

    private func shot(_ name: String) throws {
        let file = URL(fileURLWithPath: directory).appendingPathComponent("\(name).png")
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }
}
