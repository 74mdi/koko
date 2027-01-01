import Foundation

/// One appearance: what a device shows and what the account stores.
struct AppearanceChoice: Equatable {
    var theme: String
    var shape: String
    var accent: String
}

/// What a launch does with the account's appearance and this device's choice.
enum AppearanceDecision: Equatable {
    /// Send this device's choice to the account.
    case publish(AppearanceChoice)
    /// Take the account's value and show it here.
    case apply(AppearanceChoice)
}

/// The order the launch sync works in, as a decision rather than a branch buried in a callback.
///
/// The case that matters is the one a person actually hits: a choice made on this phone was refused by the account,
/// and the account still holds an older value. Applying the older value would silently revert the newer choice, clear
/// the failure line and leave the account holding something nobody chose - a worse outcome than the original bug,
/// because it looks like it worked. So an unsaved local choice outranks the account, and the launch publishes it.
enum AppearanceSync {
    static func decide(unsaved: Bool, account: AppearanceChoice?, local: AppearanceChoice) -> AppearanceDecision {
        if unsaved { return .publish(local) }
        if let account { return .apply(account) }
        return .publish(local)
    }
}
