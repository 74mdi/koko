import Foundation

/// The generated UniFFI binding exposes network calls as Swift async functions.
/// The app's own screens never use async/await: every call goes through here,
/// runs on a background queue and answers on the main queue.
final class Core {
    static let shared = Core()
    private let work = DispatchQueue(label: "koko.core", qos: .userInitiated)
    private(set) var core: KokoCore?

    func open(_ done: @escaping (Error?) -> Void) {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("koko").path
        work.async {
            do {
                try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
                self.core = try KokoCore.open(dataDir: dir, persistToken: true)
                DispatchQueue.main.async { done(nil) }
            } catch {
                DispatchQueue.main.async { done(error) }
            }
        }
    }

    func signIn(server: String, username: String, password: String, register: Bool, done: @escaping (Error?) -> Void) {
        guard let core = core else { return done(NSError(domain: "koko", code: 1)) }
        let sema = DispatchSemaphore(value: 0)
        var failure: Error?
        work.async {
            Thread.detachNewThread {
                // bridge the generated async call without exposing it to screens
                Task {
                    do { try await core.signIn(server: server, username: username, password: password, register: register) } catch { failure = error }
                    sema.signal()
                }
                sema.wait()
                DispatchQueue.main.async { done(failure) }
            }
        }
    }
}
