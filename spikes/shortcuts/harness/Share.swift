// Shares some text with the test app's extension, as the Share menu of an app would.
//   Share list | Share <text or https address>
import AppKit

final class Watcher: NSObject, NSSharingServiceDelegate {
    func sharingService(_ service: NSSharingService, didShareItems items: [Any]) { print("shared"); exit(0) }
    func sharingService(_ service: NSSharingService, didFailToShareItems items: [Any], error: Error) {
        print("failed:", error); exit(1)
    }
}
setvbuf(stdout, nil, _IONBF, 0)
let words = CommandLine.arguments.dropFirst().first ?? "list"
let item: Any = URL(string: words).flatMap { $0.scheme == "https" ? $0 as NSURL : nil } ?? words as NSString
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let watcher = Watcher()
DispatchQueue.main.async {
    let offered = NSSharingService.sharingServices(forItems: [item])
    print("offered:", offered.map(\.title))
    let named = NSSharingService(named: .init("md.russ.spike.Shortcuts.Share"))
    print("by name:", named?.title ?? "none", "can:", named?.canPerform(withItems: [item]) ?? false)
    if words == "list" { exit(0) }
    guard let service = offered.first(where: { $0.title == "Russ.MD Spike" }) ?? named else {
        print("not offered"); exit(1)
    }
    service.delegate = watcher
    service.perform(withItems: [item])
}
DispatchQueue.main.asyncAfter(deadline: .now() + 6) { print("nothing after 6 s"); exit(2) }
app.run()
