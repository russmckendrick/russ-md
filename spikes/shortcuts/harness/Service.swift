// Calls the test app’s entry in the Services menu, with a pasteboard of its own.
import AppKit
let board = NSPasteboard.withUniqueName(); board.clearContents(); board.setString("From the service", forType: .string)
let before = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"
print("performed:", NSPerformService("Add to Spike’s Note", board))
Thread.sleep(forTimeInterval: 2)
print("front app changed:", before != (NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"))
