import UIKit

final class ChatViewController: UIViewController, UITableViewDataSource, UITextFieldDelegate {
    private let channelId: Int64
    private let table = UITableView()
    private let input = UITextField()
    private var messages: [FfiMessage] = []
    private var bottom = NSLayoutConstraint()

    init(channelId: Int64, name: String) {
        self.channelId = channelId
        super.init(nibName: nil, bundle: nil)
        title = name
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        table.dataSource = self
        table.backgroundColor = .black
        table.separatorStyle = .none
        table.keyboardDismissMode = .interactive
        input.placeholder = "message"
        input.borderStyle = .roundedRect
        input.returnKeyType = .send
        input.delegate = self
        for v in [table, input] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false; view.addSubview(v) }
        bottom = input.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -6)
        NSLayoutConstraint.activate([
            table.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            table.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            table.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            table.bottomAnchor.constraint(equalTo: input.topAnchor, constant: -6),
            input.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            input.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            bottom,
        ])
        NotificationCenter.default.addObserver(self, selector: #selector(keyboard(_:)), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        Core.shared.core?.setForeground(channelId: channelId)
        reload()
    }

    @objc private func keyboard(_ n: Notification) {
        guard let end = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let overlap = max(0, view.bounds.height - view.convert(end, from: nil).minY - view.safeAreaInsets.bottom)
        bottom.constant = -6 - overlap
        view.layoutIfNeeded()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        Core.shared.core?.setForeground(channelId: nil)
    }

    func reload() {
        guard let core = Core.shared.core else { return }
        messages = core.cached(channelId: channelId, before: nil, limit: 100).reversed()
        table.reloadData()
        if !messages.isEmpty { table.scrollToRow(at: IndexPath(row: messages.count - 1, section: 0), at: .bottom, animated: false) }
        core.markRead(channelId: channelId)
    }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { messages.count }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let m = messages[indexPath.row]
        let cell = UITableViewCell(style: .subtitle, reuseIdentifier: nil)
        cell.backgroundColor = .black
        cell.textLabel?.text = m.author
        cell.textLabel?.textColor = .lightGray
        cell.textLabel?.font = .systemFont(ofSize: 12)
        cell.detailTextLabel?.text = m.deleted ? "(deleted)" : m.content
        cell.detailTextLabel?.textColor = .white
        cell.detailTextLabel?.numberOfLines = 0
        cell.selectionStyle = .none
        return cell
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let text = (textField.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let core = Core.shared.core else { return false }
        textField.text = ""
        _ = try? core.send(channelId: channelId, content: text, replyTo: nil)
        reload()
        return false
    }
}
