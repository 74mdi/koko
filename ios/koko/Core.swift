import Foundation
import UIKit
import UserNotifications

extension Notification.Name {
    static let kokoEvent = Notification.Name("koko.event")
}

/// Events arrive on a core thread. Hand them to the main queue as notifications.
final class Listener: EventListener {
    func onEvent(event: FfiEvent) {
        DispatchQueue.main.async {
            #if DEBUG
            // The trace is how a frame that disagrees with the code gets explained: a sign-out at second sixty is
            // invisible in a screenshot except as "the login screen", and the reason is the whole diagnosis.
            switch event {
            case .connected: SimTrace.note("event: connected")
            case .disconnected: SimTrace.note("event: disconnected")
            case let .signedOut(reason): SimTrace.note("event: signed out, reason=\(reason)")
            default: break
            }
            #endif
            NotificationCenter.default.post(name: .kokoEvent, object: nil, userInfo: ["event": event])
            if case let .notify(channelId, _, author, content, _, _) = event { Alerts.show(channelId: channelId, author: author, content: content) }
            if case let .signedOut(reason) = event { Session.ended(reason: reason) }
        }
    }
}

/// The one place the window's root is replaced.
///
/// Two things went wrong with doing it anywhere. A session that ends by itself must not leave the last conversation
/// on screen: the core clears its own cache - messages, outbox and the stored token - before it reports the end, but
/// each screen holds its own copy of what it was showing and only reloads on a message event, so the previous
/// account's conversation stayed readable until someone navigated away or the app restarted. And there was a second
/// path that did the same swap by hand from settings, so the two could drift.
///
/// The third thing is why this waits. `window.rootViewController = ...` tears the whole view tree down, and when it
/// lands while a navigation controller is still running a transition - which is exactly what happens when the
/// session ends as a chat screen is being popped - UIKit is asked to remove a tree it is still animating. So the
/// swap waits for the transition that is in flight to finish, and always happens on a later turn of the run loop
/// than the event that asked for it.
enum Root {
    static func showLogin(reason: String? = nil) {
        #if DEBUG
        // Every root swap says so, with where it came from: the frames showed the login screen at ~160 s in a run
        // whose trace had no `session ended` line, and a swap that cannot be attributed is a frame that cannot be
        // explained.
        SimTrace.note("root: showLogin reason=\(reason ?? "-") caller=\(Thread.callStackSymbols.dropFirst().prefix(3).joined(separator: " | "))")
        #endif
        let swap = {
            guard let win = UIApplication.shared.keyWindow else { return }
            let login = LoginViewController()
            login.endedReason = reason
            win.rootViewController = UINavigationController(rootViewController: login)
        }
        if let nav = UIApplication.shared.keyWindow?.rootViewController as? UINavigationController,
           let running = nav.transitionCoordinator {
            running.animate(alongsideTransition: nil) { _ in DispatchQueue.main.async(execute: swap) }
        } else {
            DispatchQueue.main.async(execute: swap)
        }
    }
}

/// A session that ended by itself returns to the login screen, with the reason on it.
enum Session {
    static func ended(reason: String) {
        #if DEBUG
        SimTrace.note("session ended: \(reason)")
        #endif
        Root.showLogin(reason: reason)
    }
}

/// Local alerts while the app is running. There is no push on iOS yet (no APNs, no Google),
/// so nothing arrives once the system suspends the app.
enum Alerts {
    static var enabled: Bool {
        get { UserDefaults.standard.object(forKey: "notify") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "notify") }
    }
    static var hideText: Bool {
        get { UserDefaults.standard.bool(forKey: "hideText") }
        set { UserDefaults.standard.set(newValue, forKey: "hideText") }
    }
    static var looking: Int64?

    /// Ask only when nobody has answered yet. iOS shows its permission dialog once per install and answers `denied`
    /// silently after that, so asking on every launch is a request the app already knows the answer to - and in a
    /// simulator it puts a system dialog in the middle of every picture taken of the app.
    static func ask() {
        #if DEBUG
        if ProcessInfo.processInfo.environment["KOKO_SIM_NO_ASK"] != nil { return }
        #endif
        let centre = UNUserNotificationCenter.current()
        centre.getNotificationSettings { settings in
            guard settings.authorizationStatus == .notDetermined else { return }
            centre.requestAuthorization(options: [.alert, .sound]) { _, _ in }
        }
    }

    static func show(channelId: Int64, author: String, content: String) {
        guard enabled, looking != channelId else { return }
        let c = UNMutableNotificationContent()
        c.title = hideText ? "koko" : author
        c.body = hideText ? "New message" : content
        c.sound = .default
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
    }
}

/// The binding is built with koko-ffi's `blocking` feature, so network calls are plain blocking functions and the app
/// uses no Swift concurrency, which is what lets it run on iOS 12. Every call goes through `run`: it runs the
/// call on a background queue and answers on the main queue.
final class Core {
    static let shared = Core()
    private let work = DispatchQueue(label: "koko.core", qos: .userInitiated)
    private let calls = DispatchQueue(label: "koko.calls", qos: .userInitiated, attributes: .concurrent)
    private let listener = Listener()
    private(set) var core: KokoCore?

    func open(_ done: @escaping (Error?) -> Void) {
        if core != nil { return done(nil) }
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("koko").path
        work.async {
            do {
                try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
                let c = try KokoCore.open(dataDir: dir, persistToken: true)
                c.startEvents(listener: self.listener)
                self.core = c
                DispatchQueue.main.async { done(nil) }
            } catch {
                DispatchQueue.main.async { done(error) }
            }
        }
    }

    func run(_ call: @escaping (KokoCore) throws -> Void, done: @escaping (Error?) -> Void) {
        guard let core = core else { return done(NSError(domain: "koko", code: 1)) }
        calls.async {
            var failure: Error?
            do { try call(core) } catch { failure = error }
            DispatchQueue.main.async { done(failure) }
        }
    }

    func signIn(server: String, username: String, password: String, register: Bool, done: @escaping (Error?) -> Void) {
        run({ try $0.signIn(server: server, username: username, password: password, register: register) }, done: done)
    }
}
