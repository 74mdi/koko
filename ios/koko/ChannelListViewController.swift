import UIKit

final class ChannelListViewController: UITableViewController {
    private struct Row { let id: Int64; let title: String; let unread: Int64; var category: Int64? = nil; var cats: [FfiCategory] = [] }
    private var rows: [[Row]] = []
    private var titles: [String] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        title = "koko"
        navigationItem.hidesBackButton = true
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .add, target: self, action: #selector(plus))
        navigationItem.rightBarButtonItem = UIBarButtonItem(title: "settings", style: .plain, target: self, action: #selector(settings))
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokoEvent, object: nil)
        Alerts.ask()
        // Follow the theme saved on the account, like the other clients.
        Core.shared.run({ c in
            if let a = c.appearanceGet() {
                DispatchQueue.main.async { Theme.set(theme: a.theme, accent: a.accent.isEmpty ? nil : a.accent) }
            }
        }, done: { _ in })
        tableView.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(pressed(_:))))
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

    private func confirmLeave(_ s: FfiServer) {
        let a = UIAlertController(title: "leave \(s.name)?", message: "You can rejoin with a new invite.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "leave", style: .destructive) { _ in Core.shared.run({ try $0.leaveServer(serverId: s.id) }, done: self.failed) })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    private func confirmDelete(_ s: FfiServer) {
        let a = UIAlertController(title: "delete \(s.name)?", message: "Every channel and message goes, for everyone. This cannot be undone. Type its name to confirm.", preferredStyle: .alert)
        a.addTextField { $0.placeholder = "server name"; $0.autocapitalizationType = .none; $0.autocorrectionType = .no }
        a.addAction(UIAlertAction(title: "delete", style: .destructive) { _ in
            guard a.textFields?.first?.text == s.name else { return }
            Core.shared.run({ try $0.deleteServer(serverId: s.id, name: s.name) }, done: self.failed)
        })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    @objc private func plus() {
        let sheet = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        sheet.addAction(UIAlertAction(title: "new server", style: .default) { _ in
            self.ask("new server", "name") { n in Core.shared.run({ _ = try $0.createServer(name: n) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "join with invite code", style: .default) { _ in
            self.ask("join a server", "invite code") { c in Core.shared.run({ _ = try $0.joinServer(code: c) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "message someone", style: .default) { _ in
            self.ask("message someone", "username") { u in Core.shared.run({ _ = try $0.openDm(username: u) }, done: self.failed) }
        })
        for s in Core.shared.core?.state()?.servers ?? [] {
            sheet.addAction(UIAlertAction(title: "new channel in \(s.name)", style: .default) { _ in
                self.ask("new channel", "name") { n in Core.shared.run({ _ = try $0.createChannel(serverId: s.id, name: n) }, done: self.failed) }
            })
            sheet.addAction(UIAlertAction(title: "invite link for \(s.name)", style: .default) { _ in
                Core.shared.run({ c in let code = try c.createInvite(serverId: s.id); DispatchQueue.main.async { UIPasteboard.general.string = code; self.failed(NSError(domain: "koko", code: 0, userInfo: [NSLocalizedDescriptionKey: "invite code copied: \(code)"])) } }, done: { _ in })
            })
            sheet.addAction(UIAlertAction(title: s.role == .owner ? "delete \(s.name)" : "leave \(s.name)", style: .destructive) { _ in
                s.role == .owner ? self.confirmDelete(s) : self.confirmLeave(s)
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
        // The list is where a create, a join or a kick is refused, so the sentence has to land here too: a refusal
        // shown only inside a conversation would be invisible for every action taken from this screen.
        case let .refused(message):
            navigationItem.prompt = message
        default: break
        }
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    override func tableView(_ tableView: UITableView, willDisplayHeaderView view: UIView, forSection section: Int) {
        (view as? UITableViewHeaderFooterView)?.textLabel?.textColor = Theme.palette.ink2
        (view as? UITableViewHeaderFooterView)?.contentView.backgroundColor = Theme.palette.surface
    }

    /// Per server: channels without a category first, then one section per category, newest category first.
    func reload() {
        guard let st = Core.shared.core?.state() else { return }
        titles = []
        rows = []
        for sv in st.servers {
            let make = { (c: FfiChannel) in Row(id: c.id, title: "# " + c.name, unread: c.unread, category: c.category, cats: sv.categories) }
            let loose = sv.channels.filter { c in !sv.categories.contains { $0.id == c.category } }
            titles.append(sv.name)
            rows.append(loose.map(make))
            for cat in sv.categories.reversed() {
                titles.append("\(sv.name) / \(cat.name)")
                rows.append(sv.channels.filter { $0.category == cat.id }.map(make))
            }
        }
        titles.append("direct messages")
        rows.append(st.dms.map { Row(id: $0.id, title: $0.name, unread: $0.unread) })
        tableView.reloadData()
        autoOpenIfAsked()
        autoRefuseIfAsked()
    }

    /// Long-press a channel to move it into a category (admins; the server says no otherwise).
    @objc private func pressed(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let ip = tableView.indexPathForRow(at: g.location(in: tableView)) else { return }
        let r = rows[ip.section][ip.row]
        guard !r.cats.isEmpty else { return }
        let sheet = UIAlertController(title: r.title, message: "move to", preferredStyle: .actionSheet)
        let move = { (cat: Int64?) in Core.shared.run({ try $0.setChannelCategory(channelId: r.id, category: cat) }, done: self.failed) }
        if r.category != nil && r.cats.contains(where: { $0.id == r.category }) { sheet.addAction(UIAlertAction(title: "no category", style: .default) { _ in move(nil) }) }
        for cat in r.cats.reversed() where cat.id != r.category { sheet.addAction(UIAlertAction(title: cat.name, style: .default) { _ in move(cat.id) }) }
        sheet.addAction(UIAlertAction(title: "cancel", style: .cancel))
        sheet.popoverPresentationController?.sourceView = tableView.cellForRow(at: ip)
        present(sheet, animated: true)
    }

    override func numberOfSections(in tableView: UITableView) -> Int { rows.count }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? { titles[section] }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows[section].count }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        let r = rows[indexPath.section][indexPath.row]
        cell.textLabel?.text = r.title
        cell.detailTextLabel?.text = r.unread > 0 ? String(r.unread) : nil
        cell.backgroundColor = Theme.palette.bg
        cell.textLabel?.textColor = Theme.palette.ink
        cell.detailTextLabel?.textColor = Theme.palette.accent
        return cell
    }

    /// Debug builds only: when the simulator job asks, open the first channel so the chat screen is the picture.
    /// Nothing in a release build reads this.
    /// Debug builds only: ask the server for something it must refuse, so the sentence the app draws for a refusal is
    /// proved by a frame instead of by reading the switch. This lives here rather than on the chat screen because the
    /// chat screen is popped and re-pushed during the draft proof, and a block scheduled on it fires into nothing -
    /// which is exactly what the first attempt at this did: a green run whose frame was the login screen. The list
    /// outlives the whole run, and a join is refused from the list anyway.
    private static var refuseScheduled = false
    private static var simFlowScheduled = false

    private func autoRefuseIfAsked() {
        #if DEBUG
        guard ProcessInfo.processInfo.environment["KOKO_SIM_REFUSE"] != nil else { return }
        // The list reloads many times during a run, and a hook that scheduled itself on every reload sent fourteen
        // join requests at once in the run that proved this. One request, once.
        guard !Self.refuseScheduled else { return }
        Self.refuseScheduled = true
        // Said out loud at load, so a run that never reaches the request says so in its trace instead of looking green.
        SimTrace.note("refuse: scheduled for 150s from now")
        DispatchQueue.main.asyncAfter(deadline: .now() + 290) { [weak self] in
            // A refused kick, not a refused join. The join is a direct call whose error comes back to the caller and
            // is swallowed by the closure below, so nothing reaches the screen - which is what the run of 09:23
            // showed: the request went out, the frame did not change. A kick is an action the core reports as a
            // `Refused` event, which is the path the screen draws, and alice owns this server so the server answers
            // with a refusal rather than a permission error of the app's own making.
            // The earlier attempt kicked a user who does not exist: the server answered 404, no session ended, and
            // the frame showed the chat still signed in - a green run that proved nothing about the sentence. The
            // session is now ended for real by the harness (its rows are deleted, which is what a logout does), and
            // this asks the server to carry a frame on a token it no longer knows. The auth refusal the server sends
            // back is the one path in the core that draws "Your session ended. Sign in again." on the login screen.
            SimTrace.note("refuse: sending on a token the server has forgotten")
            Core.shared.run({ _ = try $0.send(channelId: 1, content: "does this still work", replyTo: nil) }, done: { e in
                let what = e == nil ? "ok" : "error"
                SimTrace.note("refuse: send returned " + what)
            })
            // The sentence is cleared long after the shutter opens: the previous run cleared it at twenty-five seconds
            // and the screenshot came at forty, so the frame caught an empty prompt and the run looked green and
            // proved nothing.
            DispatchQueue.main.asyncAfter(deadline: .now() + 90) { [weak self] in
                self?.navigationItem.prompt = nil
                if let nav = self?.navigationController, let top = nav.topViewController, top !== self {
                    top.navigationItem.prompt = nil
                }
            }
        }
        #endif
    }

    private func autoOpenIfAsked() {
        #if DEBUG
        guard ProcessInfo.processInfo.environment["KOKO_SIM_OPEN"] != nil else { return }
        // Once, not once per appearance. The list reloads and reappears many times in a run, and every appearance used
        // to schedule another full set of pops and pushes: they then race each other, the stack gets popped past the
        // list, and the frames show the login screen while nothing has ended the session. That is what the runs of
        // 2026-12-30 photographed at about 160 seconds, and the trace's missing `root: showLogin` line is the proof it
        // was navigation and not a sign-out.
        guard !Self.simFlowScheduled else { return }
        Self.simFlowScheduled = true
        let flat = rows.flatMap { $0 }
        guard let first = flat.first else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
            guard let self, self.navigationController?.topViewController === self else { return }
            self.navigationController?.pushViewController(ChatViewController(channelId: first.id, name: first.title), animated: false)
        }
        // The draft proof: leave this channel for another one and come back. The words can only still be in the
        // composer if they were kept outside the screen that held them. Debug only, like the hook above.
        guard ProcessInfo.processInfo.environment["KOKO_SIM_DRAFT"] != nil, flat.count > 1 else { return }
        let second = flat[1]
        // The stays are long on purpose: a simulator screenshot takes 10-25 seconds to run, so a short visit to the
        // other channel could be over before the shutter opens and the frame would prove nothing. Each pop and push
        // gets its own turn of the run loop: doing both in one block left the pushed screen laid out but empty, and
        // a frame of that says nothing about drafts.
        func step(_ after: Double, _ what: String, _ go: @escaping (UINavigationController) -> Void) {
            DispatchQueue.main.asyncAfter(deadline: .now() + after) { [weak self] in
                guard let nav = self?.navigationController else { return }
                #if DEBUG
                SimTrace.note("nav: \(what)")
                #endif
                go(nav)
            }
        }
        // Two minutes of sitting in the chat first. If the app ends its own session while nothing happens, that is a
        // defect of its own and the idle frame is where it shows; without that frame a sign-out would look like the
        // result of going back.
        step(120, "back to the list") { nav in nav.popViewController(animated: false) }
        step(122, "open \(second.title)") { nav in nav.pushViewController(ChatViewController(channelId: second.id, name: second.title), animated: false) }
        step(190, "back to the list again") { nav in nav.popViewController(animated: false) }
        step(192, "open \(first.title) again") { nav in nav.pushViewController(ChatViewController(channelId: first.id, name: first.title), animated: false) }
        #endif
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let r = rows[indexPath.section][indexPath.row]
        navigationController?.pushViewController(ChatViewController(channelId: r.id, name: r.title), animated: true)
    }
}
