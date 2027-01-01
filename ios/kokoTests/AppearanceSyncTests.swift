import XCTest
@testable import koko

/// The order the launch sync works in, with the case a person actually hits: a choice refused by the account, then a
/// fresh launch while the account still holds an older value. Applying the older value would revert the newer choice,
/// clear the failure line and leave the account holding something nobody chose.
final class AppearanceSyncTests: XCTestCase {
    private let dark = AppearanceChoice(theme: "dark", shape: "rounded", accent: "#ff8800")
    private let light = AppearanceChoice(theme: "light", shape: "rounded", accent: "")

    func testAnUnsavedChoiceOutranksTheAccountsOlderValue() {
        XCTAssertEqual(AppearanceSync.decide(unsaved: true, account: light, local: dark), .publish(dark))
    }

    func testWithoutAnUnsavedChoiceTheAccountWins() {
        XCTAssertEqual(AppearanceSync.decide(unsaved: false, account: light, local: dark), .apply(light))
    }

    func testWithNothingOnTheAccountThisDevicePublishesItsOwn() {
        XCTAssertEqual(AppearanceSync.decide(unsaved: false, account: nil, local: dark), .publish(dark))
    }

    /// The wrong order, written down so the test can fail if the branch is ever swapped back.
    func testApplyingTheOlderValueOverAnUnsavedChoiceIsNotWhatHappens() {
        XCTAssertNotEqual(AppearanceSync.decide(unsaved: true, account: light, local: dark), .apply(light))
    }
}
