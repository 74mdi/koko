import UIKit

final class SettingsViewController: UITableViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        title = "settings"
        navigationItem.rightBarButtonItem = UIBarButtonItem(barButtonSystemItem: .done, target: self, action: #selector(close))
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        applyTheme()
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    @objc private func close() { dismiss(animated: true) }

    private let accents = KokoThemes.accents

    /// Sections: 0 theme, 1 accent, 2 notifications, 3 account.
    override func numberOfSections(in tableView: UITableView) -> Int { 4 }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
        ["Theme", "Accent color", "Notifications", "Account"][section]
    }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        [KokoThemes.all.count, accents.count, 2, 1][section]
    }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? {
        switch section {
        case 1: return appearanceSave.footer
        case 2: return "Alerts only show while koko is running. There is no push on iOS yet."
        default: return nil
        }
    }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
        let p = Theme.palette
        cell.backgroundColor = p.surface
        cell.textLabel?.textColor = p.ink
        switch indexPath.section {
        case 0:
            let t = KokoThemes.all[indexPath.row].name
            cell.textLabel?.text = t
            cell.accessoryType = t == Theme.name ? .checkmark : .none
        case 1:
            let a = accents[indexPath.row]
            cell.textLabel?.text = a.name
            cell.textLabel?.textColor = Theme.color(a.hex)
            cell.accessoryType = (Theme.accentHex ?? "").lowercased() == a.hex ? .checkmark : .none
        case 3:
            cell.textLabel?.text = "sign out"
            cell.textLabel?.textColor = .systemRed
        default:
            let sw = UISwitch()
            sw.tag = indexPath.row
            sw.isOn = indexPath.row == 0 ? Alerts.enabled : Alerts.hideText
            sw.addTarget(self, action: #selector(flip(_:)), for: .valueChanged)
            cell.textLabel?.text = indexPath.row == 0 ? "Notify me about new messages" : "Hide the text and sender"
            cell.accessoryView = sw
            cell.selectionStyle = .none
        }
        return cell
    }

    /// What the footer under the theme and accent rows says: the promise, or what happened instead.
    private var appearanceSave: AppearanceSave = AppearanceSave.stored(failed: Theme.appearanceSaveFailed)

    /// Puts the footer and the stored flag in step with what a save did, so the next launch starts from the truth.
    private func show(_ state: AppearanceSave) {
        appearanceSave = state
        Theme.appearanceSaveFailed = state.isFailure
        tableView.reloadSections(IndexSet(integer: 1), with: .none)
    }

    @objc private func flip(_ s: UISwitch) {
        if s.tag == 0 { Alerts.enabled = s.isOn; if s.isOn { Alerts.ask() } } else { Alerts.hideText = s.isOn }
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        if indexPath.section <= 1 {
            var theme = Theme.name
            var accent = Theme.accentHex
            if indexPath.section == 0 { theme = KokoThemes.all[indexPath.row].name } else { accent = accents[indexPath.row].hex }
            Theme.set(theme: theme, accent: accent)
            let t = theme, a = accent ?? ""
            // The write's result is the footer's whole subject, so it is read: a refused write must stop the screen
            // promising that other devices will follow, because they will not.
            Core.shared.run({ c in
                let cur = c.appearanceGet()
                try c.appearanceSet(theme: t, shape: cur?.shape ?? "rounded", accent: a)
            }, done: { [weak self] error in
                guard let self else { return }
                self.show(AppearanceSave.after(error: error))
            })
            return
        }
        guard indexPath.section == 3 else { return }
        Core.shared.run({ try $0.signOut() }) { [weak self] _ in
            // The same path a session that ends by itself takes, so there is one root swap in the app and not two.
            self?.dismiss(animated: true) { Root.showLogin() }
        }
    }
}
