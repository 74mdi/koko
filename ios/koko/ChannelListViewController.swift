import UIKit

final class ChannelListViewController: UITableViewController {
    private struct Row { let id: Int64; let title: String; let unread: Int64 }
    private var rows: [[Row]] = []
    private var titles: [String] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "koko"
        navigationItem.hidesBackButton = true
        tableView.backgroundColor = .black
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .add, target: self, action: #selector(plus))
        navigationItem.rightBarButtonItem = UIBarButtonItem(title: "settings", style: .plain, target: self, action: #selector(settings))
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokoEvent, object: nil)
        Alerts.ask()
        reload()
    }

    private func ask(_ title: String, _ placeholder: String, _ go: @escaping (String) -> Void) {
        let a = UIAlertController(title: title, message: nil, preferredStyle: .alert)
        a.addTextField { $0.placeholder = placeholder; $0.autocapitalizationType = .none }
        a.addAction(UIAlertAction(title: "ok", style: .default) { _ in
            let t = (a.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            if !t.isEmpty { go(t) }
        })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    private func failed(_ err: Error?) {
        guard let err = err else { return reload() }
        let a = UIAlertController(title: "that did not work", message: "\(err)", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: true)
    }

    @objc private func plus() {
        let sheet = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        sheet.addAction(UIAlertAction(title: "new server", style: .default) { _ in
            self.ask("new server", "name") { n in Core.shared.run({ _ = try await $0.createServer(name: n) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "join with invite code", style: .default) { _ in
            self.ask("join a server", "invite code") { c in Core.shared.run({ _ = try await $0.joinServer(code: c) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "message someone", style: .default) { _ in
            self.ask("message someone", "username") { u in Core.shared.run({ _ = try await $0.openDm(username: u) }, done: self.failed) }
        })
        for s in Core.shared.core?.state()?.servers ?? [] {
            sheet.addAction(UIAlertAction(title: "new channel in \(s.name)", style: .default) { _ in
                self.ask("new channel", "name") { n in Core.shared.run({ _ = try await $0.createChannel(serverId: s.id, name: n) }, done: self.failed) }
            })
            sheet.addAction(UIAlertAction(title: "invite link for \(s.name)", style: .default) { _ in
                Core.shared.run({ c in let code = try await c.createInvite(serverId: s.id); DispatchQueue.main.async { UIPasteboard.general.string = code; self.failed(NSError(domain: "koko", code: 0, userInfo: [NSLocalizedDescriptionKey: "invite code copied: \(code)"])) } }, done: { _ in })
            })
        }
        sheet.addAction(UIAlertAction(title: "cancel", style: .cancel))
        sheet.popoverPresentationController?.barButtonItem = navigationItem.leftBarButtonItem
        present(sheet, animated: true)
    }

    @objc private func settings() {
        present(UINavigationController(rootViewController: SettingsViewController(style: .grouped)), animated: true)
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case .stateChanged, .channelRead, .messagesChanged: reload()
        default: break
        }
    }

    func reload() {
        guard let st = Core.shared.core?.state() else { return }
        titles = st.servers.map { $0.name } + ["direct messages"]
        rows = st.servers.map { s in s.channels.map { Row(id: $0.id, title: "# " + $0.name, unread: $0.unread) } }
        rows.append(st.dms.map { Row(id: $0.id, title: $0.name, unread: $0.unread) })
        tableView.reloadData()
    }

    override func numberOfSections(in tableView: UITableView) -> Int { rows.count }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? { titles[section] }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows[section].count }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        let r = rows[indexPath.section][indexPath.row]
        cell.textLabel?.text = r.title
        cell.detailTextLabel?.text = r.unread > 0 ? String(r.unread) : nil
        cell.backgroundColor = .black
        cell.textLabel?.textColor = .white
        return cell
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let r = rows[indexPath.section][indexPath.row]
        navigationController?.pushViewController(ChatViewController(channelId: r.id, name: r.title), animated: true)
    }
}
