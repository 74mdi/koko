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
    /// Where the person had got to: the index of the first message that was unread when this chat opened. Opening
    /// marks the channel read, so it is taken before that, and it only stands for the opening load.
    private var unreadAt: Int?
    /// The message the "new messages" line sits above. Kept by id because the list changes under the index: a
    /// reload that shifts rows must move the line with its message, and a line whose message is gone must go, not
    /// be dropped because its number is now out of range - dropping it marks messages read that nobody read.
    private var unreadMarkerId: Int64?
    private var unreadCount = 0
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
        #if DEBUG
        SimTrace.note("chat open id=\(channelId) name=\(channelName)")
        #endif
        table.dataSource = self
        syncFilesOnce()
        navigationItem.rightBarButtonItems = [UIBarButtonItem(title: "search", style: .plain, target: self, action: #selector(searchTapped)), UIBarButtonItem(title: "members", style: .plain, target: self, action: #selector(membersTapped))]
        table.separatorStyle = .none
        table.contentInset = UIEdgeInsets(top: 6, left: 0, bottom: 6, right: 0)
        table.keyboardDismissMode = .interactive
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        Theme.field(input)
        Theme.placeholder(input, "message")
        input.returnKeyType = .send
        input.delegate = self
        input.text = Drafts.get(channelId)
        input.addTarget(self, action: #selector(draftChanged), for: .editingChanged)
        // Debug builds only: the simulator job asks for a half-written message so the frame can show it surviving a
        // trip to another channel and back. It goes through the same handler a keystroke does. Nothing in a release
        // build reads this.
        #if DEBUG
        // Debug builds only: the simulator job asks the list to scroll to the newest message at a chosen moment, so a
        // frame can photograph a picture that sits below the fold when the channel opens at the top. It moves the
        // scroll view's own offset rather than an index path, because the row numbering depends on whether the
        // new-messages line is a section. Nothing in a release build reads this.
        // Everything below is inside `#if DEBUG` and inside a check for the launch variable, so a release build does
        // not compile it and a debug build without KOKO_SIM_SCROLL_AT never starts the timer. That gating is the only
        // thing standing between this and a re-assert loop that would drag a person back to the bottom every two
        // seconds while they read history - so it stays a launch-variable-only path, never a default.
        //
        // The deadline is acted on twice: at the next reload (on screen, with real bounds) and on a two-second tick
        // (for a screen that sits still past the deadline with no reload to hang the scroll on). The first attempt
        // used a single timer with no reload path and fired while the controller was off screen; the trace had no
        // line at all, which is how that was told apart from a scroll that ran and was undone.
        if let at = ProcessInfo.processInfo.environment["KOKO_SIM_SCROLL_AT"].flatMap(Double.init) {
            simScrollAfter = SimTrace.startedAt.addingTimeInterval(at)
            // A tick, not a single shot: the reload path covers a list that is rebuilt, and this covers a screen
            // that sits still past the deadline with no reload to hang the scroll on. Either one fires, whichever
            // comes first, and both only act when this screen is actually on display.
            // The harness touches Documents/sim-poke and this answers within 200 ms with a fresh view line, so the
            // line it asserts on is the state at the shutter rather than the state up to two seconds earlier.
            simPokeTick = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] t in
                guard let self else { t.invalidate(); return }
                let poke = SimTrace.pokeURL
                guard FileManager.default.fileExists(atPath: poke.path) else { return }
                try? FileManager.default.removeItem(at: poke)
                guard self.view.window != nil, self.navigationController?.visibleViewController === self else { return }
                self.noteViewLine()
            }
            simScrollTick = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] t in
                guard let self else { t.invalidate(); return }
                // The deadline is not cleared when the scroll happens: the tick keeps running afterwards so the
                // table can report what it is showing at the moment of a capture. The first version cleared it and
                // the reporting died with it - the trace had a scroll line and no view line, which is how a capture
                // came to assert on code that ran rather than on the picture.
                guard let due = self.simScrollAfter, Date() >= due else { return }
                // Visible, not merely in a window: a controller can sit in the navigation stack with a window while
                // another one is on screen, and that is exactly how a trace came to report offset=309 atBottom=yes
                // while the frame showed the top of the channel. Only the controller the person is looking at acts.
                guard self.view.window != nil, !self.messages.isEmpty else { return }
                guard self.navigationController?.visibleViewController === self else { return }
                // Re-assert the bottom on every tick rather than once: a reload between the scroll and the capture
                // puts the list back where the reader was, and the capture has to find it where the frame claims.
                let y = max(0, self.table.contentSize.height - self.table.bounds.height)
                if abs(self.table.contentOffset.y - y) > 1 {
                    self.table.setContentOffset(CGPoint(x: 0, y: y), animated: false)
                    if !self.simScrolled {
                        self.simScrolled = true
                        SimTrace.note("scrolled to the newest message: \(self.messages.count) rows, offset \(Int(y)), by tick")
                    }
                }
                self.noteViewLine()
            }
        }
        if let words = ProcessInfo.processInfo.environment["KOKO_SIM_DRAFT"], !Drafts.seeded {
            Drafts.seeded = true
            input.text = words
            draftChanged()
        }
        #endif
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
        if let st = Core.shared.core?.state() {
            unreadCount = Int(st.servers.flatMap { $0.channels }.first { $0.id == channelId }?.unread ?? 0)
        }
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
        // A refusal that is not about the session: the core already turned the server's fragment into a sentence,
        // so it is shown as it arrives. Nothing drew this event before, which left a refused action looking like a
        // successful one - the same silent refusal the desktop fixed in 4.3.35, one layer out.
        case let .refused(message):
            navigationItem.prompt = message
        case let .sendFailed(_, id, reason) where id == channelId:
            navigationItem.prompt = "message not sent: \(reason)"
            gone = channelGone()
            if gone {
                // No composer to give the words back to, so they stay on the screen under the reason.
                applyGone()
            } else if let words = lastSent, !words.isEmpty {
                input.text = words
                Drafts.set(channelId, words)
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

    /// A `File` frame only reaches the connections that were there when the message was sent, so a channel opened
    /// later has to ask the server for its files: without this every file older than the socket looks like a message
    /// with nothing on it. Once per open, and the list is redrawn when the answer lands.
    private var filesSynced = false
    private func syncFilesOnce() {
        guard !filesSynced, Core.shared.core != nil else { return }
        filesSynced = true
        let ch = channelId
        // The FFI is built with the blocking feature, so this is a plain call: it goes on Core's own serial queue,
        // never on the main thread, and the list is redrawn when the answer lands.
        Core.shared.run({ try $0.syncFiles(channelId: ch) }, done: { [weak self] _ in self?.reload() })
    }

    #if DEBUG
    /// When the simulator job wants the list at the newest message; nil once it has happened.

    /// What the table is showing, written to the trace.
    ///
    /// Called from the two-second tick and, since 2027-01-01, from the poke file the harness touches just before it
    /// takes a picture. The tick alone left up to two seconds between the line and the shutter, and that gap is how a
    /// trace came to name a row the frame did not show at the bottom. Called on demand, the line and the frame are the
    /// same instant by construction rather than by luck.
    private func noteViewLine() {
        // What the table actually shows, every couple of seconds, so a capture can assert on the picture
        // instead of on the fact that some code ran. The first version of this proved only the latter: the
        // trace said the scroll happened and the frame still showed the top of the channel.
        let top = self.table.indexPathsForVisibleRows?.sorted().first
        let row = top.map { $0.section == 0 ? $0.row : (self.unreadAt ?? 0) + $0.row }
        let id = row.flatMap { $0 >= 0 && $0 < self.messages.count ? self.messages[$0].id : nil }
        // atBottom says whether the newest message is actually on screen, which is the only fact that makes
        // a frame evidence of the picture below the fold. "The list moved" was satisfied by 69 points of
        // scroll that left the tall picture off screen, so the state is named rather than inferred.
        let maxY = max(0, self.table.contentSize.height - self.table.bounds.height)
        let atBottom = self.table.contentOffset.y >= maxY - 1
        // What this line names, and what it used to claim. The field was called `bottomFile` and read as "the
        // file on the bottom row of the screen" - the frame showed three rows drawn below that picture, so the
        // name claimed something the pixels contradicted. It measures the last row UITableView reports as
        // visible, which is not the same thing, and on 2027-01-01 it was made one leg of a proof it could not
        // carry. It is now named for what it measures, and the picture's own row is reported separately so the
        // claim "the tall picture is on screen" can be read directly instead of inferred from a name.
        let visible = self.table.indexPathsForVisibleRows?.sorted() ?? []
        func messageIndex(_ ip: IndexPath) -> Int { ip.section == 0 ? ip.row : (self.unreadAt ?? 0) + ip.row }
        let visibleMessages = visible.map(messageIndex)
        let lastRow = visibleMessages.last
        let lastFile = lastRow.flatMap { row -> String? in
            guard row >= 0, row < self.messages.count else { return nil }
            return Core.shared.core?.attachment(messageId: self.messages[row].id)?.name
        }
        // The row that carries the tall picture, and whether the table is showing it right now.
        let pictureRow = self.messages.firstIndex { Core.shared.core?.attachment(messageId: $0.id)?.name == "koko-big.png" }
        let pictureOnScreen = pictureRow.map { visibleMessages.contains($0) } ?? false
        // The numbers that decide what a table can do on its own. On 2027-01-01 the list moved from offset 294 to -6 in
        // 237 ms with no app code running between the two readings - no reload line, no scroll line, the same controller
        // - so the cause was UIKit adjusting something, and a line that prints only the offset cannot say which. These
        // are printed every time so the next occurrence names it: -6 is the top inset, so an inset that grew, or a
        // content size that shrank to nothing and came back, is what to look for.
        SimTrace.note("view: id=\(self.simInstance) offset=\(Int(self.table.contentOffset.y)) inset=\(Int(self.table.contentInset.top))/\(Int(self.table.adjustedContentInset.top)) content=\(Int(self.table.contentSize.height)) bounds=\(Int(self.table.bounds.height)) sections=\(self.table.numberOfSections) topRow=\(row.map(String.init) ?? "none") topId=\(id.map(String.init) ?? "none") rows=\(self.messages.count) atBottom=\(atBottom ? "yes" : "no") lastVisibleRowFile=\(lastFile ?? "none") pictureRow=\(pictureRow.map(String.init) ?? "none") pictureOnScreen=\(pictureOnScreen ? "yes" : "no")")
    }

    private var simScrollAfter: Date?
    private var simScrollTick: Timer?
    private var simPokeTick: Timer?
    private var simScrolled = false
    /// Which chat controller is speaking. The harness leaves a channel and comes back, so there is more than one of
    /// these alive; without an identity a trace line cannot be matched to the table it describes.
    private let simInstance = Int.random(in: 1000...9999)
    #endif

    func reload() {
        guard let core = Core.shared.core else { return }
        // Oldest first, by id, the way Android does it: the core hands back newest-first, and the chat read
        // newest-first on the screen - visible only once there is more than one message in it.
        // Where the person is, before the list changes under them. The row is turned into a message id here and the
        // decision about what to do with it is ChatScrollPlan's, which is tested without a table.
        let visible = table.indexPathsForVisibleRows?.sorted().first
        let topIndex = visible.map { $0.section == 0 ? $0.row : (unreadAt ?? 0) + $0.row }
        let topId: Int64? = topIndex.flatMap { $0 >= 0 && $0 < messages.count ? messages[$0].id : nil }
        let topOffset = visible.flatMap { ip -> Double? in
            guard ip.section < table.numberOfSections, ip.row < table.numberOfRows(inSection: ip.section) else { return nil }
            return Double(table.rectForRow(at: ip).minY - table.contentOffset.y)
        } ?? 0
        // A threshold, not an equality: a list that shifts by a point must not stop a send from following the newest.
        let atBottom = messages.isEmpty || table.contentOffset.y + table.bounds.height >= table.contentSize.height - 40
        if let q = query { messages = core.search(query: q, channelId: channelId, serverId: nil, limit: 100).sorted { $0.id < $1.id } }
        else { messages = core.cached(channelId: channelId, before: nil, limit: 100).sorted { $0.id < $1.id } }
        #if DEBUG
        SimTrace.note("chat reload id=\(channelId) messages=\(messages.count)")
        #endif
        table.reloadData()
        #if DEBUG
        // Debug builds only: the simulator job asks for the list to be at the newest message after a deadline, so a
        // frame can photograph a picture that sits below the fold when the channel opens at the top.
        if let due = simScrollAfter, Date() >= due, !messages.isEmpty, !simScrolled {
            simScrolled = true
            // After the layout pass, not inside it: a setContentOffset during a reload is clamped back to the top by
            // the layout that follows it, which is what the trace showed - the scroll at offset 294 and, three
            // milliseconds later, the table at -6 with the first message on top.
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.table.layoutIfNeeded()
                let y = max(0, self.table.contentSize.height - self.table.bounds.height)
                self.table.setContentOffset(CGPoint(x: 0, y: y), animated: false)
                SimTrace.note("scrolled to the newest message: \(self.messages.count) rows, offset \(Int(y))")
            }
        }
        #endif
        // The line goes above the first message that was unread when the screen opened, once there is a list to put
        // it in - the cache is empty at the moment a chat opens.
        // The line follows the message it was put above, so a reload that inserts rows above it moves the line down
        // with its message - that is right, not a bug: the line means "everything below here is new", and the
        // message below it has not changed. Only when that message is genuinely gone does the line go with it; a
        // marker that is merely out of range still stands for messages nobody has read.
        if unreadAt != nil {
            if let id = unreadMarkerId, let i = messages.firstIndex(where: { $0.id == id }) {
                unreadAt = i
            } else {
                unreadAt = nil
                unreadMarkerId = nil
            }
        }
        if unreadAt == nil, unreadCount > 0, !messages.isEmpty, query == nil {
            let at = messages.count - unreadCount
            if at > 0 && at < messages.count {
                unreadAt = at
                unreadMarkerId = messages[at].id
            } else if at <= 0 {
                // Every message here is unread: the line belongs above the first one, where a section header cannot
                // go, so it is the table's own header.
                table.tableHeaderView = newMessagesLabel()
            }
        }
        let plan = ChatScrollPlan.plan(ids: messages.map { $0.id }, markerRow: unreadAt,
                                       reader: .init(topId: topId, topOffset: topOffset, atBottom: atBottom))
        // A row is still checked against the table before it is used: the plan speaks for the model, and the table is
        // the thing that throws when it is asked for a row it does not have.
        if let t = plan.target, t.section < table.numberOfSections, t.row < table.numberOfRows(inSection: t.section) {
            table.scrollToRow(at: IndexPath(row: t.row, section: t.section),
                              at: plan.position == .bottom ? .bottom : .top, animated: false)
            if plan.offsetShift != 0 {
                table.contentOffset.y = max(0, table.contentOffset.y + CGFloat(plan.offsetShift))
            }
        }
        core.markRead(channelId: channelId)
    }

    private func newMessagesLabel() -> UILabel {
        let l = UILabel()
        l.text = "new messages"
        l.font = .systemFont(ofSize: 12, weight: .semibold)
        l.textColor = Theme.palette.accent
        l.backgroundColor = Theme.palette.bg
        // Tall enough that the nav bar's edge does not cut the text in half; the table also gets a small top inset.
        l.frame = CGRect(x: 0, y: 0, width: table.bounds.width, height: 34)
        return l
    }

    func numberOfSections(in tableView: UITableView) -> Int { unreadAt == nil ? 1 : 2 }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        guard let at = unreadAt else { return messages.count }
        return section == 0 ? at : messages.count - at
    }

    func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
        section == 1 ? "new messages" : nil
    }

    func tableView(_ tableView: UITableView, willDisplayHeaderView view: UIView, forSection section: Int) {
        (view as? UITableViewHeaderFooterView)?.textLabel?.textColor = Theme.palette.accent
        (view as? UITableViewHeaderFooterView)?.contentView.backgroundColor = Theme.palette.bg
    }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let index = indexPath.section == 0 ? indexPath.row : (unreadAt ?? 0) + indexPath.row
        let m = messages[index]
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
        cell.clearFile()
        if let a = Core.shared.core?.attachment(messageId: m.id) {
            let filePath = Core.shared.core?.attachmentPath(messageId: m.id)
            var drewPicture = false
            if a.mime.hasPrefix("image/"), let fp = filePath, let img = UIImage(contentsOfFile: fp) {
                cell.showPicture(img, name: a.name, bytes: a.size, color: p.ink2)
                drewPicture = true
            }
            if !drewPicture {
                cell.showFile(a.name, bytes: a.size, background: p.surface2, color: p.ink2)
            }
            if let fp = filePath {
                cell.onOpenFile = { [weak self] in self?.openAttachment(fp) }
            }
        }
        if let id = m.replyTo, let q = messages.first(where: { $0.id == id }) {
            cell.showQuote("\(q.author)  \(q.content.split(separator: "\n").first.map(String.init) ?? "")", background: p.surface2, color: p.ink2) { [weak self] in
                guard let self = self, let at = self.messages.firstIndex(where: { $0.id == id }) else { return }
                self.table.scrollToRow(at: IndexPath(row: at, section: 0), at: .top, animated: true)
            }
        }
        cell.selectionStyle = .none
        return cell
    }

    /// The whole file, one tap away from the picture or the card. A preview when the system has one for that type,
    /// and the share sheet when it does not - either way the file is reachable, which the card alone never made it.
    private var docPreview: UIDocumentInteractionController?

    func openAttachment(_ path: String) {
        let url = URL(fileURLWithPath: path)
        let d = UIDocumentInteractionController(url: url)
        docPreview = d
        if !d.presentPreview(animated: true) {
            let share = UIActivityViewController(activityItems: [url], applicationActivities: nil)
            share.popoverPresentationController?.sourceView = view
            present(share, animated: true)
        }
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

    @objc private func draftChanged() { Drafts.set(channelId, input.text ?? "") }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let text = (textField.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let core = Core.shared.core else { return false }
        textField.text = ""
        Drafts.clear(channelId)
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
    private let fileBox = UIView()
    private let fileLabel = UILabel()
    private let pictureView = UIImageView()
    /// The picture's height is worked out from its own shape and the row's width, so the image fills its view exactly
    /// instead of being letterboxed inside a full-width one - which is what made it look centred while everything else
    /// in the row is flush left.
    private var pictureHeight: NSLayoutConstraint!
    private var pictureAspect: CGFloat = 1
    private var onQuote: (() -> Void)?
    /// Called when the picture or the card is tapped: the whole file is one tap away, the way it is on Android now.
    var onOpenFile: (() -> Void)?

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
        fileLabel.font = .systemFont(ofSize: 12)
        fileLabel.lineBreakMode = .byTruncatingMiddle
        fileLabel.translatesAutoresizingMaskIntoConstraints = false
        fileBox.layer.cornerRadius = 3
        fileBox.isHidden = true
        fileBox.addSubview(fileLabel)
        NSLayoutConstraint.activate([
            fileLabel.topAnchor.constraint(equalTo: fileBox.topAnchor, constant: 3),
            fileLabel.bottomAnchor.constraint(equalTo: fileBox.bottomAnchor, constant: -3),
            fileLabel.leadingAnchor.constraint(equalTo: fileBox.leadingAnchor, constant: 6),
            fileLabel.trailingAnchor.constraint(equalTo: fileBox.trailingAnchor, constant: -6),
        ])
        // Fill and crop at the centre, the rule all four clients share: the picture is as wide as the column, its
        // height is capped at 240 points, and the part that does not fit is cropped evenly top and bottom. Fit drew a
        // tall photo as an 80-point ribbon in the middle of a 360-point column, which is the one thing worse than a
        // crop: a picture nobody can see, in a gap everybody can.
        pictureView.contentMode = .scaleAspectFill
        // The image view's own intrinsic size is the image's pixel size, and at required priority it beat the height
        // constraint: the frame showed a 240x160 picture drawn 445 points tall, so the cap was never applied. These two
        // let the constraint win.
        pictureView.setContentHuggingPriority(.defaultLow, for: .vertical)
        pictureView.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        pictureView.clipsToBounds = true
        pictureView.layer.cornerRadius = 4
        pictureView.isHidden = true
        pictureView.isUserInteractionEnabled = true
        pictureView.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(fileTapped)))
        let stack = UIStackView(arrangedSubviews: [author, quoteBox, body, pictureView, fileBox])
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
            pictureView.widthAnchor.constraint(equalTo: stack.widthAnchor),
        ])
        pictureHeight = pictureView.heightAnchor.constraint(equalToConstant: 0)
        pictureHeight.isActive = true
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func showQuote(_ text: String, background: UIColor, color: UIColor, onTap: @escaping () -> Void) {
        quoteLabel.text = text
        quoteLabel.textColor = color
        quoteBox.backgroundColor = background
        quoteBox.isHidden = false
        onQuote = onTap
    }

    /// A file on the message: its name and its size, the same card Android draws. The picture itself is not drawn
    /// yet - that needs a download path on this platform - so this says what arrived without pretending to show it.
    func showFile(_ name: String, bytes: Int64, background: UIColor, color: UIColor) {
        fileLabel.text = "\(name)  \(Self.humanSize(bytes))"
        fileLabel.textColor = color
        fileBox.backgroundColor = background
        fileBox.isHidden = false
    }

    /// A picture on a message: the picture itself, with its name and size under it so nothing the card said is lost.
    /// The card stays the fallback for a file that is not an image, for bytes that have not arrived, and for a decode
    /// that fails - a card is honest, a blank space is not.
    func showPicture(_ image: UIImage, name: String, bytes: Int64, color: UIColor) {
        pictureView.image = image
        pictureAspect = image.size.height > 0 ? image.size.width / image.size.height : 1
        setNeedsLayout()
        pictureView.isHidden = false
        fileLabel.text = "\(name)  \(Self.humanSize(bytes))"
        fileLabel.textColor = color
        fileBox.isHidden = false
    }

    /// Nothing on this row carries a file: the row is reused, so both have to be cleared.
    func clearFile() {
        pictureView.isHidden = true
        pictureView.image = nil
        fileBox.isHidden = true
        onOpenFile = nil
    }

    override func layoutSubviews() {
        if !pictureView.isHidden {
            let width = max(1, contentView.bounds.width - 32)
            pictureHeight.constant = min(240, width / max(0.01, pictureAspect))
        }
        super.layoutSubviews()
    }

    @objc private func fileTapped() { onOpenFile?() }

    /// What the row is showing, for the tests that check a reused cell does not keep the last message's picture.
    var pictureIsHidden: Bool { pictureView.isHidden }
    /// The drawn height in points, for the test that checks the cap on a large image rather than trusting a photograph.
    var pictureDrawnHeight: CGFloat { pictureView.frame.height }
    /// The width the picture is drawn at, and the width of the column it sits in - the pair the fill rule is checked
    /// against, so "fills the column" is a measurement rather than a hope.
    var pictureDrawnWidth: CGFloat { pictureView.frame.width }
    var pictureColumnWidth: CGFloat { max(1, contentView.bounds.width - 32) }
    var pictureImage: UIImage? { pictureView.image }
    var cardIsHidden: Bool { fileBox.isHidden }

    static func humanSize(_ n: Int64) -> String {
        if n < 1024 { return "\(n) B" }
        if n < 1024 * 1024 { return "\(n / 1024) KB" }
        return String(format: "%.1f MB", Double(n) / (1024 * 1024))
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

/// Words typed but not sent, kept per channel. Android has had this since 4.3.10 and the desktop since 4.3.26; iOS
/// kept the composer in the view controller, so going back to the channel list threw the words away - the one client
/// where a half-written message could not survive a glance at another channel. Keyed by channel id, held for the
/// life of the process, cleared on send.
#if DEBUG
/// A line per step, written where the simulator job can read it afterwards. Frames say what a screen looked like;
/// when a frame and the code disagree this says which screen it was, what the draft held, and how many messages the
/// chat had. Debug builds only - a release build carries none of this.
enum SimTrace {
    /// When this process started, so a deadline can be measured from launch rather than from whenever a particular
    /// chat screen happened to be created. The first attempt measured it from the screen's own init and the deadline
    /// moved every time the harness changed channels - the screen on display at the deadline was a new one, and the
    /// scroll never ran.
    static let startedAt = Date()
    static var url: URL {
        let d = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        return d.appendingPathComponent("sim-trace.log")
    }
    /// The file the harness touches to ask for a line right now. It sits beside the trace so the harness resolves one
    /// container path and gets both.
    /// The name is long on purpose. Swift stores a short string literal (15 UTF-8 bytes or fewer) inline in the code
    /// rather than in the binary's string table, so a grep for "sim-poke" finds nothing even in a build that has the
    /// code - which is what the shipped-binary guard found on 2027-01-01, and why it was blind in both directions.
    /// Past that length the bytes have to live in __cstring, where the guard can see them.
    static let pokeName = "sim-poke-please-print-the-view-line"
    static var pokeURL: URL {
        let d = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        return d.appendingPathComponent(pokeName)
    }
    static func note(_ line: String) {
        // Read and rewrite rather than FileHandle: close() is iOS 13+ and this app targets iOS 12, which the
        // simulator build said out loud - "error: 'close()' is only available in iOS 13.0 or newer".
        let old = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        try? (old + "koko-sim \(line)\n").write(to: url, atomically: true, encoding: .utf8)
    }
}
#endif

enum Drafts {
    private static var byChannel: [Int64: String] = [:]
    /// Debug only: set once the simulator job's half-written message has been put in, so coming back to the channel
    /// shows what was kept rather than typing it again.
    static var seeded = false
    static func get(_ channelId: Int64) -> String {
        #if DEBUG
        SimTrace.note("draft get id=\(channelId) chars=\((byChannel[channelId] ?? "").count)")
        #endif
        return byChannel[channelId] ?? ""
    }
    static func set(_ channelId: Int64, _ text: String) {
        if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { byChannel.removeValue(forKey: channelId) }
        else { byChannel[channelId] = text }
        #if DEBUG
        SimTrace.note("draft set id=\(channelId) chars=\(text.count)")
        #endif
    }
    static func clear(_ channelId: Int64) {
        byChannel.removeValue(forKey: channelId)
        #if DEBUG
        SimTrace.note("draft clear id=\(channelId)")
        #endif
    }
}
