import XCTest
@testable import koko

/// The settings footer's two answers. The point of the second one: a refused write must not leave the promise that
/// the choice follows to other devices standing, because nothing was saved anywhere but this phone.
final class AppearanceSaveTests: XCTestCase {
    func testAWriteThatWorkedKeepsThePromise() {
        let state = AppearanceSave.after(error: nil)
        XCTAssertEqual(state, .idle)
        XCTAssertEqual(state.footer, "Theme and accent are saved on your account so your other devices follow.")
        XCTAssertFalse(state.footer.lowercased().contains("could not"), "a successful write must not mention a failure")
    }

    func testARefusedWriteReplacesThePromise() {
        let state = AppearanceSave.after(error: NSError(domain: "koko", code: 1))
        XCTAssertEqual(state, .failed)
        XCTAssertEqual(state.footer, "Could not save this on your account. It applies on this device; other devices will not follow.")
        // The failure line has to say the two things the promise said, in the negative: it did not reach the account,
        // and the other devices will not follow. A line that only said "could not save" would leave the reader
        // wondering whether it still follows them around.
        XCTAssertTrue(state.footer.contains("other devices will not follow"))
        XCTAssertFalse(state.footer.contains("saved on your account so your other devices follow"))
    }

    /// The question a launch asks: does the footer go back to the promise after a refused save? It must not. The
    /// state is recorded, so a new process starts from what actually happened, and only a save that succeeds clears it.
    func testANewProcessStartsFromWhatTheLastRunRecorded() {
        XCTAssertEqual(AppearanceSave.stored(failed: true), .failed)
        XCTAssertEqual(AppearanceSave.stored(failed: true).footer, AppearanceSave.failed.footer)
        XCTAssertEqual(AppearanceSave.stored(failed: false), .idle)
        XCTAssertTrue(AppearanceSave.failed.isFailure, "a failure has to be remembered")
        XCTAssertFalse(AppearanceSave.idle.isFailure, "the promise is the default, not something to store")
    }

    /// The two states must not read the same, or the screen cannot tell a person which happened.
    func testTheTwoStatesDoNotReadTheSame() {
        XCTAssertNotEqual(AppearanceSave.idle.footer, AppearanceSave.failed.footer)
    }
}
