import UIKit

/// The user's theme and accent, from the same tokens as every other client (design/tokens.json).
/// Theme, accent and shape sync to the account; the shape setting has no effect on iPhone.
enum Theme {
    static let changed = Notification.Name("koko.theme")

    static var name: String { UserDefaults.standard.string(forKey: "theme") ?? "dark" }
    static var accentHex: String? { UserDefaults.standard.string(forKey: "accent") }

    static var palette: KokoPalette {
        let base = (KokoThemes.all.first { $0.name == name } ?? KokoThemes.all[0]).palette
        guard let hex = accentHex, let a = color(hex) else { return base }
        return KokoPalette(bg: base.bg, surface: base.surface, surface2: base.surface2, highlight: base.highlight, ink: base.ink, ink2: base.ink2, ink3: base.ink3, line: base.line, accent: a, onAccent: base.onAccent, ok: base.ok, warn: base.warn, danger: base.danger, mention: base.mention, scrim: base.scrim)
    }

    static func color(_ hex: String) -> UIColor? {
        let h = hex.trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        guard h.count == 6, let v = UInt32(h, radix: 16) else { return nil }
        return kokoColor(v << 8 | 0xff)
    }

    static func set(theme: String, accent: String?) {
        UserDefaults.standard.set(theme, forKey: "theme")
        if let a = accent { UserDefaults.standard.set(a, forKey: "accent") } else { UserDefaults.standard.removeObject(forKey: "accent") }
        NotificationCenter.default.post(name: changed, object: nil)
    }

    /// Colors for the system chrome: navigation bar, keyboard and switches follow light or dark.
    static func style(_ nav: UINavigationController?) {
        let p = palette
        nav?.view.window?.overrideUserInterfaceStyle = name == "light" ? .light : .dark
        nav?.navigationBar.barTintColor = p.surface
        nav?.navigationBar.tintColor = p.accent
        nav?.navigationBar.titleTextAttributes = [.foregroundColor: p.ink]
        nav?.navigationBar.isTranslucent = false
    }
}
