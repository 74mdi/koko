import XCTest
@testable import koko

/// The decisions a reload makes, tested without a table.
final class ChatScrollPlanTests: XCTestCase {
    private let ids: [Int64] = [1, 2, 3, 4]

    /// The crash's shape: a reload arrives with more rows than the scroll was computed against, while the reader is
    /// reading history. The plan must keep them on the message they were reading, not send them to the last row.
    func testMoreRowsWhileReadingKeepsTheReadersPlace() {
        let plan = ChatScrollPlan.plan(ids: ids, markerRow: nil,
                                       reader: .init(topId: 2, topOffset: 12, atBottom: false))
        XCTAssertEqual(plan.target, ChatScrollPlan.Row(section: 0, row: 1))
        XCTAssertEqual(plan.position, .top)
        XCTAssertEqual(plan.offsetShift, -12)
    }

    func testFewerRowsWhileReadingKeepsTheReadersPlace() {
        let plan = ChatScrollPlan.plan(ids: [1, 2], markerRow: nil,
                                       reader: .init(topId: 2, topOffset: 0, atBottom: false))
        XCTAssertEqual(plan.target, ChatScrollPlan.Row(section: 0, row: 1))
        XCTAssertEqual(plan.offsetShift, 0)
    }

    /// A send happens from the bottom, so the newest message is followed - but only because the reader was there.
    func testAtBottomFollowsTheNewestMessage() {
        let plan = ChatScrollPlan.plan(ids: ids + [5], markerRow: nil,
                                       reader: .init(topId: 4, topOffset: 0, atBottom: true))
        XCTAssertEqual(plan.target, ChatScrollPlan.Row(section: 0, row: 4))
        XCTAssertEqual(plan.position, .bottom)
    }

    func testAnEmptyListHasNothingToLandOn() {
        let plan = ChatScrollPlan.plan(ids: [], markerRow: nil,
                                       reader: .init(topId: nil, topOffset: 0, atBottom: true))
        XCTAssertNil(plan.target)
    }

    /// The reader's message was deleted and they were not at the bottom: nothing is scrolled rather than guessed at.
    func testTheReadersMessageGoneScrollsNothing() {
        let plan = ChatScrollPlan.plan(ids: ids, markerRow: nil,
                                       reader: .init(topId: 99, topOffset: 4, atBottom: false))
        XCTAssertNil(plan.target)
    }

    /// A marker above row 2 splits the list: rows 0..<2 are section 0, the rest are section 1.
    func testAMarkerSplitsTheSections() {
        let plan = ChatScrollPlan.plan(ids: ids, markerRow: 2,
                                       reader: .init(topId: 4, topOffset: 0, atBottom: true))
        XCTAssertEqual(plan.target, ChatScrollPlan.Row(section: 1, row: 1))
        XCTAssertEqual(plan.markerRow, 2)
    }

    func testAMarkerAboveTheFirstRowLeavesSectionZeroEmpty() {
        let plan = ChatScrollPlan.plan(ids: ids, markerRow: 0,
                                       reader: .init(topId: 1, topOffset: 0, atBottom: false))
        XCTAssertEqual(plan.target, ChatScrollPlan.Row(section: 1, row: 0))
    }
}
