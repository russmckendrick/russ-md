// Draws the widgets to files, to be looked at without putting them anywhere, and says what the
// sandbox lets a program with their entitlements read. draw.sh builds and runs it.
import SwiftUI
import WidgetKit

@MainActor
func draw(_ view: some View, _ size: CGSize, _ name: String, _ scheme: ColorScheme) {
    let back = scheme == .dark ? Color(white: 0.13) : .white
    let whole = view.padding(16).frame(width: size.width, height: size.height).background(back)
        .clipShape(RoundedRectangle(cornerRadius: 22)).padding(12)
        .environment(\.colorScheme, scheme)
    let drawer = ImageRenderer(content: whole)
    drawer.scale = 2
    guard let image = drawer.cgImage else { return print("not drawn: \(name)") }
    let file = URL(fileURLWithPath: CommandLine.arguments[2]).appendingPathComponent("\(name).png")
    let to = CGImageDestinationCreateWithURL(file as CFURL, "public.png" as CFString, 1, nil)!
    CGImageDestinationAddImage(to, image, nil)
    print("\(name): \(CGImageDestinationFinalize(to))")
}

@main
struct Draw {
    @MainActor
    static func main() throws {
        let arguments = CommandLine.arguments
        if arguments[1] == "read" {
            for path in arguments.dropFirst(2) {
                do {
                    let data = try Data(contentsOf: URL(fileURLWithPath: path))
                    print("read \(data.count) bytes: \(path)")
                } catch { print("refused, \((error as NSError).code): \(path)") }
            }
            let new = URL(fileURLWithPath: arguments[2]).deletingLastPathComponent().appendingPathComponent("new")
            do { try Data().write(to: new); print("wrote beside it") } catch { print("refused to write beside it") }
            return
        }
        let left = try JSONDecoder().decode(Left.self, from: Data(contentsOf: URL(fileURLWithPath: arguments[3])))
        let small = CGSize(width: 170, height: 170), medium = CGSize(width: 364, height: 170)
        for (word, scheme) in [("light", ColorScheme.light), ("dark", .dark)] {
            let entry = Entry(date: .now, todos: left.todos)
            draw(TodosView(entry: entry, family: .systemSmall), small, "todos-small-\(word)", scheme)
            draw(TodosView(entry: entry, family: .systemMedium), medium, "todos-medium-\(word)", scheme)
            draw(AddView(entry: entry), medium, "add-medium-\(word)", scheme)
        }
        let tomorrow = Entry(date: .now.addingTimeInterval(86400), todos: left.todos)
        draw(TodosView(entry: tomorrow, family: .systemMedium), medium, "todos-tomorrow", .light)
        draw(TodosView(entry: Entry(date: .now, todos: nil), family: .systemSmall), small, "todos-none", .light)
    }
}
