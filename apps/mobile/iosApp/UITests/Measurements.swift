/// Start time, and paging through a long list. Run against an optimised build
/// (`just mobile-ios-measure`), already signed in to a server with a large workspace; a
/// simulator's figures compare runs with each other and say nothing about a phone.

import XCTest

@MainActor
final class Measurements: XCTestCase {
    func testStartTime() {
        let options = XCTMeasureOptions()
        options.iterationCount = 5
        measure(metrics: [XCTApplicationLaunchMetric()], options: options) {
            XCUIApplication().launch()
        }
    }

    /// Through the Engineering team's issues, `LIST_PAGES` swipes of it (60 by default).
    func testALongList() throws {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 20))
        app.backToTheTabs()
        let mine = app.tabBars.buttons["My issues"]
        XCTAssertTrue(mine.waitForExistence(timeout: 20), "signed in")
        // From the first page of a tab the switcher opens its menu at once.
        mine.tap()
        let tab = app.tabBars.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Switch view'"))
            .firstMatch
        XCTAssertTrue(tab.waitForExistence(timeout: 10), "Switch view")
        tab.tap()
        if !app.buttons["Settings"].waitForExistence(timeout: 10) { tab.tap() }
        row("Teams", in: app).tap()
        row("Engineering", in: app).tap()
        XCTAssertTrue(app.navigationBars["Engineering"].waitForExistence(timeout: 20))

        let swipes = Int(ProcessInfo.processInfo.environment["LIST_PAGES"] ?? "") ?? 60
        let list = app.collectionViews.firstMatch
        var seen = 0
        let started = Date()
        for turn in 1...swipes {
            list.swipeUp(velocity: .fast)
            if turn % 10 == 0 {
                seen = max(seen, furthest(in: app))
                print("measure: \(turn) swipes, as far as issue row \(seen), \(Int(-started.timeIntervalSinceNow)) s")
            }
        }
        // The list still answers, and the app is alive.
        XCTAssertTrue(app.navigationBars["Engineering"].exists)
    }

    private func row(_ name: String, in app: XCUIApplication) -> XCUIElement {
        let found = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", name)).firstMatch
        XCTAssertTrue(found.waitForExistence(timeout: 20), name)
        return found
    }

    /// The highest issue number shown, as a sign of how far the list has been read.
    private func furthest(in app: XCUIApplication) -> Int {
        let labels = app.buttons.matching(NSPredicate(format: "label MATCHES %@", ".*ENG-[0-9]+: .*"))
            .allElementsBoundByIndex.map(\.label)
        return labels.compactMap { label in
            label.range(of: "ENG-[0-9]+", options: .regularExpression)
                .flatMap { Int(label[$0].dropFirst(4)) }
        }.max() ?? 0
    }
}
