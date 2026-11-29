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

    override func numberOfSections(in tableView: UITableView) -> Int { 3 }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? { section == 1 ? "Appearance" : nil }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        section == 0 ? 2 : (section == 1 ? KokoThemes.all.count + accents.count : 1)
    }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? {
        section == 0 ? "Alerts only show while koko is running. There is no push on iOS yet." : nil
    }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
        let p = Theme.palette
        cell.backgroundColor = p.surface
        cell.textLabel?.textColor = p.ink
        if indexPath.section == 1 {
            let themes = KokoThemes.all
            if indexPath.row < themes.count {
                let t = themes[indexPath.row].name
                cell.textLabel?.text = "theme: \(t)"
                cell.accessoryType = t == Theme.name ? .checkmark : .none
            } else {
                let a = accents[indexPath.row - themes.count]
                cell.textLabel?.text = "accent: \(a.name)"
                cell.textLabel?.textColor = Theme.color(a.hex)
                cell.accessoryType = (Theme.accentHex ?? "").lowercased() == a.hex ? .checkmark : .none
            }
            return cell
        }
        if indexPath.section == 2 {
            cell.textLabel?.text = "sign out"
            cell.textLabel?.textColor = .systemRed
            return cell
        }
        let sw = UISwitch()
        sw.tag = indexPath.row
        sw.isOn = indexPath.row == 0 ? Alerts.enabled : Alerts.hideText
        sw.addTarget(self, action: #selector(flip(_:)), for: .valueChanged)
        cell.textLabel?.text = indexPath.row == 0 ? "Notifications (this device)" : "Hide the text and sender"
        cell.accessoryView = sw
        cell.selectionStyle = .none
        return cell
    }

    @objc private func flip(_ s: UISwitch) {
        if s.tag == 0 { Alerts.enabled = s.isOn; if s.isOn { Alerts.ask() } } else { Alerts.hideText = s.isOn }
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        if indexPath.section == 1 {
            let themes = KokoThemes.all
            var theme = Theme.name
            var accent = Theme.accentHex
            if indexPath.row < themes.count { theme = themes[indexPath.row].name } else { accent = accents[indexPath.row - themes.count].hex }
            Theme.set(theme: theme, accent: accent)
            let t = theme, a = accent ?? ""
            Core.shared.run({ c in
                let cur = await c.appearanceGet()
                try await c.appearanceSet(theme: t, shape: cur?.shape ?? "rounded", accent: a)
            }, done: { _ in })
            return
        }
        guard indexPath.section == 2 else { return }
        Core.shared.run({ try await $0.signOut() }) { [weak self] _ in
            self?.dismiss(animated: true) {
                UIApplication.shared.keyWindow?.rootViewController = UINavigationController(rootViewController: LoginViewController())
            }
        }
    }
}
