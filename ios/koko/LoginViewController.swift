import UIKit

final class LoginViewController: UIViewController {
    /// Why the last session ended, when it ended by itself rather than because someone signed out. A session the
    /// server ends is the one thing a person needs to be told about instead of being quietly returned here.
    var endedReason: String?

    private let server = UITextField()
    private let user = UITextField()
    private let pass = UITextField()
    private let status = UILabel()
    private let go = UIButton(type: .system)

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "koko"
        applyTheme()
        #if DEBUG
        // A cold start with no session lands here without going through `Root.showLogin`, which only logs the
        // transition out of a session - so a fresh install used to leave no line saying which screen it opened on, and
        // the first-launch frame had nothing to be checked against.
        SimTrace.note("root: login form")
        #endif
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        for (f, p) in [(server, "server"), (user, "username"), (pass, "password")] {
            Theme.placeholder(f, p)
            Theme.field(f)
            f.autocapitalizationType = .none
            f.autocorrectionType = .no
        }
        server.keyboardType = .URL
        pass.isSecureTextEntry = true
        status.numberOfLines = 0
        go.setTitle("sign in", for: .normal)
        go.addTarget(self, action: #selector(submit), for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [server, user, pass, go, status])
        stack.axis = .vertical
        stack.spacing = 8
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
        ])
        Core.shared.open { [weak self] err in
            if let err = err { self?.status.text = "could not open: \(err)" }
        }
        if let why = endedReason { status.text = "signed out: \(why)" }
        autoSignInIfAsked()
    }

    /// Debug builds only, and only when a caller asks for it: the simulator job in CI signs in this way so the
    /// screen after the login can be photographed. Nothing in a release build reads these variables, so a shipped
    /// app has no path that takes a password from its environment.
    /// The debug sign-in runs once per launch, not once per appearance of the login screen.
    private static var simSignedIn = false

    private func autoSignInIfAsked() {
        #if DEBUG
        // Once per launch. The login screen comes back when a session ends, and signing in again from it defeated the
        // thing the screen exists to show: the run of 13:22 ended a session for real, the sentence was drawn, and the
        // auto sign-in put the app back on the channel list in about a second, so the frames photographed the
        // recovery. A shipped app has no such path either - nobody signs you back in after the server ends your
        // session.
        guard !Self.simSignedIn else { return }
        let env = ProcessInfo.processInfo.environment
        guard let url = env["KOKO_SIM_SERVER"], let name = env["KOKO_SIM_USER"], let secret = env["KOKO_SIM_PASS"],
              !url.isEmpty, !name.isEmpty, !secret.isEmpty else { return }
        Self.simSignedIn = true
        server.text = url
        user.text = name
        pass.text = secret
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [weak self] in self?.submit() }
        #endif
    }

    @objc private func applyTheme() {
        let p = Theme.palette
        view.backgroundColor = p.bg
        status.textColor = p.ink2
        Theme.button(go)
        for f in [server, user, pass] { f.backgroundColor = p.surface2; f.textColor = p.ink; Theme.placeholder(f, f.placeholder) }
        Theme.style(navigationController)
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        applyTheme()
    }

    @objc private func submit() {
        status.text = "signing in..."
        #if DEBUG
        SimTrace.note("sign in: asking \(server.text ?? "") as \(user.text ?? "")")
        #endif
        Core.shared.signIn(server: server.text ?? "", username: user.text ?? "", password: pass.text ?? "", register: false) { [weak self] err in
            if let err = err {
                #if DEBUG
                SimTrace.note("sign in: failed \(err)")
                #endif
                self?.status.text = "failed: \(err)"; return
            }
            #if DEBUG
            SimTrace.note("sign in: ok")
            #endif
            self?.navigationController?.pushViewController(ChannelListViewController(), animated: true)
        }
    }
}
