import UIKit

final class LoginViewController: UIViewController {
    private let server = UITextField()
    private let user = UITextField()
    private let pass = UITextField()
    private let status = UILabel()
    private let go = UIButton(type: .system)

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "koko"
        view.backgroundColor = .black
        for (f, p) in [(server, "server"), (user, "username"), (pass, "password")] {
            f.placeholder = p
            f.borderStyle = .roundedRect
            f.autocapitalizationType = .none
            f.autocorrectionType = .no
        }
        server.keyboardType = .URL
        pass.isSecureTextEntry = true
        status.textColor = .lightGray
        status.numberOfLines = 0
        go.setTitle("sign in", for: .normal)
        go.addTarget(self, action: #selector(submit), for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [server, user, pass, go, status])
        stack.axis = .vertical
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            stack.centerYAnchor.constraint(equalTo: view.centerYAnchor),
        ])
        Core.shared.open { [weak self] err in
            if let err = err { self?.status.text = "could not open: \(err)" }
        }
    }

    @objc private func submit() {
        status.text = "signing in..."
        Core.shared.signIn(server: server.text ?? "", username: user.text ?? "", password: pass.text ?? "", register: false) { [weak self] err in
            if let err = err { self?.status.text = "failed: \(err)"; return }
            self?.navigationController?.pushViewController(ChannelListViewController(), animated: true)
        }
    }
}
