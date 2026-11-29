import UIKit

final class SettingsViewController: UITableViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        title = "settings"
        navigationItem.rightBarButtonItem = UIBarButtonItem(barButtonSystemItem: .done, target: self, action: #selector(close))
    }

    @objc private func close() { dismiss(animated: true) }

    override func numberOfSections(in tableView: UITableView) -> Int { 2 }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { section == 0 ? 2 : 1 }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? {
        section == 0 ? "Alerts only show while koko is running. There is no push on iOS yet." : nil
    }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
        if indexPath.section == 1 {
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
        guard indexPath.section == 1 else { return }
        Core.shared.run({ try await $0.signOut() }) { [weak self] _ in
            self?.dismiss(animated: true) {
                UIApplication.shared.keyWindow?.rootViewController = UINavigationController(rootViewController: LoginViewController())
            }
        }
    }
}
