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
        reload()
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
