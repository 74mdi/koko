import Foundation

/// What the settings screen says about the account write that saves theme and accent.
///
/// The footer used to say the choice is saved on the account so other devices follow, and the write that was meant
/// to do it had its result dropped (`done: { _ in }`), so a refused write left the promise standing and nothing
/// saved anywhere. This type is the whole decision, which is why it is here and not inside a table view controller:
/// it can be tested without a screen, and both outcomes can be stated - the promise, and what replaces it.
enum AppearanceSave: Equatable {
    /// Nothing has failed. The account holds what the screen shows.
    case idle
    /// A write was refused. The choice is on this device and nowhere else.
    case failed

    /// The line under the theme and accent rows.
    var footer: String {
        switch self {
        case .idle:
            return "Theme and accent are saved on your account so your other devices follow."
        case .failed:
            return "Could not save this on your account. It applies on this device; other devices will not follow."
        }
    }

    /// The state after a write finishes. A nil error is the only thing that keeps the promise.
    static func after(error: Error?) -> AppearanceSave {
        error == nil ? .idle : .failed
    }

    /// The state a new process starts in: what the last run recorded, not a fresh promise.
    static func stored(failed: Bool) -> AppearanceSave {
        failed ? .failed : .idle
    }

    /// Whether this state has to be remembered for the next launch.
    var isFailure: Bool { self == .failed }
}
