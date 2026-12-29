import UIKit

final class ChatViewController: UIViewController, UITableViewDataSource, UITableViewDelegate, UITextFieldDelegate {
    private let channelId: Int64
    private let channelName: String
    private let table = UITableView()
    private let input = UITextField()
    /// Shown in place of the composer when the channel is gone: the words of the message that could not be sent.
    private let lost = UILabel()
    /// "offline - messages send when you are back" above the composer. The iOS app said nothing at all when the
    /// socket dropped: a message typed then sat in the outbox and the screen looked exactly like a sent one.
    private let offline = UILabel()
    private var online = true
    private var gone = false
    private var tableBottomInput = NSLayoutConstraint()
    private var tableBottomLost = NSLayoutConstraint()
    private var messages: [FfiMessage] = []
    private var replyTo: Int64?
    private var editId: Int64?
    /// The words of the last message this screen sent, so a refusal can give them back instead of dropping them.
    private var lastSent: String?
    private var bottom = NSLayoutConstraint()

    init(channelId: Int64, name: String) {
        self.channelId = channelId
        self.channelName = name
        super.init(nibName: nil, bundle: nil)
        title = name
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        table.dataSource = self
        navigationItem.rightBarButtonItems = [UIBarButtonItem(title: "search", style: .plain, target: self, action: #selector(searchTapped)), UIBarButtonItem(title: "members", style: .plain, target: self, action: #selector(membersTapped))]
        table.separatorStyle = .none
        table.keyboardDismissMode = .interactive
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        Theme.field(input)
        Theme.placeholder(input, "message")
        input.returnKeyType = .send
        input.delegate = self
        lost.numberOfLines = 0
        lost.isHidden = true
        offline.font = .systemFont(ofSize: 12)
        offline.numberOfLines = 0
        offline.isHidden = true
        for v in [table, input, lost, offline] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false; view.addSubview(v) }
        bottom = input.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -6)
        tableBottomInput = table.bottomAnchor.constraint(equalTo: offline.topAnchor, constant: -6)
        tableBottomLost = table.bottomAnchor.constraint(equalTo: lost.topAnchor, constant: -6)
        NSLayoutConstraint.activate([
            table.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            table.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            table.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            tableBottomInput,
            input.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            input.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            bottom,
            offline.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            offline.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            offline.bottomAnchor.constraint(equalTo: input.topAnchor, constant: -4),
            lost.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            lost.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            lost.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -6),
        ])
        NotificationCenter.default.addObserver(self, selector: #selector(keyboard(_:)), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokoEvent, object: nil)
        table.delegate = self
        Alerts.looking = channelId
        Core.shared.core?.setForeground(channelId: channelId)
        online = Core.shared.core?.isOnline() ?? true
        applyConnection()
        gone = channelGone()
        if gone { applyGone() }
        reload()
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case let .messagesChanged(id) where id == channelId: reload()
        case let .outboxChanged(id) where id == channelId: reload()
        // A message the server refuses leaves the outbox either way, so without this the words disappear from a
        // list they were shown in as though they had been sent. Android learned this on the released 4.3.16 APK;
        // iOS has never said anything here, and it is the client nobody can run on the owner's own phone.
        case let .sendFailed(_, id, reason) where id == channelId:
            navigationItem.prompt = "message not sent: \(reason)"
            gone = channelGone()
            if gone {
                // No composer to give the words back to, so they stay on the screen under the reason.
                applyGone()
            } else if let words = lastSent, !words.isEmpty {
                input.text = words
            }
            lastSent = nil
            reload()
        case .connected:
            online = true
            applyConnection()
        case .disconnected:
            online = false
            applyConnection()
        case .stateChanged:
            let now = channelGone()
            if now != gone { gone = now; applyGone() }
        default: break
        }
    }

    private func applyConnection() {
        offline.isHidden = online
        offline.text = online ? "" : "offline - messages send when you are back"
        offline.textColor = Theme.palette.ink2
        view.layoutIfNeeded()
    }

    @objc private func keyboard(_ n: Notification) {
        guard let end = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let overlap = max(0, view.bounds.height - view.convert(end, from: nil).minY - view.safeAreaInsets.bottom)
        bottom.constant = -6 - overlap
        view.layoutIfNeeded()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        Alerts.looking = nil
        Core.shared.core?.setForeground(channelId: nil)
    }

    private var query: String?

    @objc private func applyTheme() {
        let p = Theme.palette
        view.backgroundColor = p.bg
        table.backgroundColor = p.bg
        lost.textColor = p.ink
        input.backgroundColor = p.surface2
        input.textColor = p.ink
        Theme.placeholder(input, input.placeholder)
        Theme.style(navigationController)
        table.reloadData()
    }

    @objc private func membersTapped() {
        guard let server = Core.shared.core?.state()?.servers.first(where: { $0.channels.contains { $0.id == channelId } }) else { return }
        navigationController?.pushViewController(MembersViewController(serverId: server.id), animated: true)
    }

    @objc private func searchTapped() {
        let a = UIAlertController(title: "search this channel", message: query == nil ? nil : "showing results for \"\(query!)\"", preferredStyle: .alert)
        a.addTextField { $0.placeholder = "words"; $0.autocapitalizationType = .none }
        a.addAction(UIAlertAction(title: "search", style: .default) { _ in
            let q = (a.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            self.query = q.isEmpty ? nil : q
            self.reload()
        })
        if query != nil { a.addAction(UIAlertAction(title: "clear", style: .destructive) { _ in self.query = nil; self.reload() }) }
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    /// A channel that no longer exists has no box to type in: offering one is a promise the app cannot keep.
    /// Android learned this on 4.3.16 and drops the composer; this is the same rule for the same reason.
    private func channelGone() -> Bool {
        guard let st = Core.shared.core?.state() else { return false }
        if st.dms.contains(where: { $0.id == channelId }) { return false }
        return !st.servers.contains { $0.channels.contains { $0.id == channelId } }
    }

    private func applyGone() {
        title = gone ? "this channel is gone" : channelName
        input.isHidden = gone
        lost.isHidden = !gone
        tableBottomInput.isActive = !gone
        tableBottomLost.isActive = gone
        if gone { lost.text = lastSent.map { "not sent: \($0)" } ?? "this channel is gone" }
        applyTheme()
    }

    func reload() {
        guard let core = Core.shared.core else { return }
        if let q = query { messages = core.search(query: q, channelId: channelId, serverId: nil, limit: 100).reversed() }
        else { messages = core.cached(channelId: channelId, before: nil, limit: 100).reversed() }
        table.reloadData()
        if !messages.isEmpty { table.scrollToRow(at: IndexPath(row: messages.count - 1, section: 0), at: .bottom, animated: false) }
        core.markRead(channelId: channelId)
    }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { messages.count }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let m = messages[indexPath.row]
        let cell = MessageCell()
        let p = Theme.palette
        cell.backgroundColor = p.bg
        cell.author.text = m.author
        cell.author.textColor = p.ink2
        if m.deleted {
            cell.body.text = "(deleted)"
            cell.body.textColor = p.ink
        } else {
            cell.body.attributedText = Markdown.render(m.content, ink: p.ink, dim: p.ink2, accent: p.accent, surface: p.surface2)
        }
        let rtl = !m.deleted && isRtl(text: m.content)
        cell.body.textAlignment = rtl ? .right : .left
        cell.author.textAlignment = rtl ? .right : .left
        if let id = m.replyTo, let q = messages.first(where: { $0.id == id }) {
            cell.showQuote("\(q.author)  \(q.content.split(separator: "\n").first.map(String.init) ?? "")", background: p.surface2, color: p.ink2) { [weak self] in
                guard let self = self, let at = self.messages.firstIndex(where: { $0.id == id }) else { return }
                self.table.scrollToRow(at: IndexPath(row: at, section: 0), at: .top, animated: true)
            }
        }
        cell.selectionStyle = .none
        return cell
    }

    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let m = messages[indexPath.row]
        guard !m.deleted else { return }
        guard let cell = tableView.cellForRow(at: indexPath) as? MessageCell else { return }
        let mine = m.author == Core.shared.core?.state()?.username
        var actions: [(String, () -> Void)] = [
            ("reply", { self.replyTo = m.id; Theme.placeholder(self.input, "replying to \(m.author)"); self.input.becomeFirstResponder() }),
            ("copy", { UIPasteboard.general.string = m.content }),
        ]
        if mine {
            actions.append(("edit", { self.editId = m.id; self.input.text = m.content; self.input.becomeFirstResponder() }))
            actions.append(("delete", { try? Core.shared.core?.delete(id: m.id); self.reload() }))
        }
        if let url = Markdown.firstLink(m.content) { actions.append(("open link", { UIApplication.shared.open(url) })); actions.append(("copy link", { UIPasteboard.general.string = url.absoluteString })) }
        tableView.deselectRow(at: indexPath, animated: false)
        cell.showMenu(actions)
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let text = (textField.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let core = Core.shared.core else { return false }
        textField.text = ""
        navigationItem.prompt = nil   // the last refusal is about the last message; this one may be fine
        if let id = editId { try? core.edit(id: id, content: text); editId = nil }
        else { lastSent = text; _ = try? core.send(channelId: channelId, content: text, replyTo: replyTo) }
        replyTo = nil
        Theme.placeholder(textField, "message")
        reload()
        return false
    }
}

/// One message: author, an optional quote chip (background only, tap jumps to the original) and the body.
final class MessageCell: UITableViewCell {
    let author = UILabel()
    let body = UILabel()
    private let quoteBox = UIView()
    private let quoteLabel = UILabel()
    private var onQuote: (() -> Void)?

    init() {
        super.init(style: .default, reuseIdentifier: nil)
        author.font = .systemFont(ofSize: 12)
        body.numberOfLines = 0
        quoteLabel.font = .systemFont(ofSize: 12)
        quoteLabel.lineBreakMode = .byTruncatingTail
        quoteLabel.translatesAutoresizingMaskIntoConstraints = false
        quoteBox.layer.cornerRadius = 3
        quoteBox.isHidden = true
        quoteBox.addSubview(quoteLabel)
        quoteBox.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(quoteTapped)))
        NSLayoutConstraint.activate([
            quoteLabel.topAnchor.constraint(equalTo: quoteBox.topAnchor, constant: 2),
            quoteLabel.bottomAnchor.constraint(equalTo: quoteBox.bottomAnchor, constant: -2),
            quoteLabel.leadingAnchor.constraint(equalTo: quoteBox.leadingAnchor, constant: 6),
            quoteLabel.trailingAnchor.constraint(equalTo: quoteBox.trailingAnchor, constant: -6),
        ])
        let stack = UIStackView(arrangedSubviews: [author, quoteBox, body])
        stack.axis = .vertical
        stack.alignment = .leading
        stack.spacing = 2
        stack.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 6),
            stack.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -6),
            stack.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -16),
            body.widthAnchor.constraint(equalTo: stack.widthAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func showQuote(_ text: String, background: UIColor, color: UIColor, onTap: @escaping () -> Void) {
        quoteLabel.text = text
        quoteLabel.textColor = color
        quoteBox.backgroundColor = background
        quoteBox.isHidden = false
        onQuote = onTap
    }

    @objc private func quoteTapped() { onQuote?() }

    /// A small bubble next to the message, the system edit menu, so nothing dims the chat.
    private var menuActions: [String: () -> Void] = [:]
    override var canBecomeFirstResponder: Bool { true }
    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool { menuActions[NSStringFromSelector(action)] != nil }

    func showMenu(_ actions: [(String, () -> Void)]) {
        menuActions = [:]
        var items: [UIMenuItem] = []
        for (title, run) in actions {
            let sel: Selector
            switch title {
            case "reply": sel = #selector(koReply)
            case "copy": sel = #selector(koCopy)
            case "edit": sel = #selector(koEdit)
            case "open link": sel = #selector(koOpen)
            case "copy link": sel = #selector(koCopyLink)
            default: sel = #selector(koDelete)
            }
            menuActions[NSStringFromSelector(sel)] = run
            items.append(UIMenuItem(title: title, action: sel))
        }
        becomeFirstResponder()
        let menu = UIMenuController.shared
        menu.menuItems = items
        menu.setTargetRect(contentView.bounds, in: contentView)
        menu.setMenuVisible(true, animated: true)
    }

    @objc private func koReply() { menuActions[NSStringFromSelector(#selector(koReply))]?() }
    @objc private func koCopy() { menuActions[NSStringFromSelector(#selector(koCopy))]?() }
    @objc private func koEdit() { menuActions[NSStringFromSelector(#selector(koEdit))]?() }
    @objc private func koCopyLink() { menuActions[NSStringFromSelector(#selector(koCopyLink))]?() }
    @objc private func koOpen() { menuActions[NSStringFromSelector(#selector(koOpen))]?() }
    @objc private func koDelete() { menuActions[NSStringFromSelector(#selector(koDelete))]?() }
}
