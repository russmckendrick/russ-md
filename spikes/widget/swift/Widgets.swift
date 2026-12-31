// Two widgets: the todos that are due, and three buttons that open the app.
// Everything WidgetKit asks for is a line in the log: subsystem md.russ.spike.Widgets.
import OSLog
import SwiftUI
import WidgetKit

let log = Logger(subsystem: "md.russ.spike.Widgets", category: "widget")
let scheme = "russmd-spikewidget"

// ----- What the app left --------------------------------------------------------------------

struct Todo: Codable, Hashable {
    /// `yyyy-mm-dd`, so that what is late is worked out when it is drawn, not when it was left.
    let due: String
    let text: String
    let note: String
    let open: URL
}

struct Left: Codable {
    let todos: [Todo]

    static func read() -> Left? {
        guard let path = Bundle.main.object(forInfoDictionaryKey: "SpikeData") as? String else {
            return nil
        }
        do {
            let data = try Data(contentsOf: URL(fileURLWithPath: path))
            let left = try JSONDecoder().decode(Left.self, from: data)
            log.notice("read \(left.todos.count) todos")
            return left
        } catch {
            log.error("not read: \(error, privacy: .public)")
            return nil
        }
    }
}

/// `yyyy-mm-dd` on the user's own calendar day.
func day(_ date: Date) -> String {
    let parts = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: date)
    return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
}

// ----- When it is drawn ---------------------------------------------------------------------

struct Entry: TimelineEntry {
    let date: Date
    /// `nil` when nothing could be read.
    let todos: [Todo]?

    var due: [Todo] { (todos ?? []).filter { $0.due <= day(date) } }
    func isLate(_ todo: Todo) -> Bool { todo.due < day(date) }

    static let sample = Entry(
        date: .now,
        todos: ["Book the room", "Send the agenda", "Call Sam about the budget"].map {
            Todo(due: day(.now), text: $0, note: "Project kickoff", open: URL(string: "\(scheme)://todo")!)
        })
}

struct Provider: TimelineProvider {
    func placeholder(in context: Context) -> Entry {
        log.notice("placeholder, \(context.family.description, privacy: .public)")
        return .sample
    }

    func getSnapshot(in context: Context, completion: @escaping @Sendable (Entry) -> Void) {
        log.notice("snapshot, \(context.family.description, privacy: .public), gallery: \(context.isPreview)")
        // The gallery shows made-up todos, not the user's.
        completion(context.isPreview ? .sample : Entry(date: .now, todos: Left.read()?.todos))
    }

    func getTimeline(in context: Context, completion: @escaping @Sendable (Timeline<Entry>) -> Void) {
        log.notice("timeline, \(context.family.description, privacy: .public)")
        let todos = Left.read()?.todos
        // One for now and one for each of the next days, so that it turns over at midnight by
        // itself, with the app closed.
        let midnight = Calendar.current.startOfDay(for: .now)
        let days = (1...7).compactMap { Calendar.current.date(byAdding: .day, value: $0, to: midnight) }
        completion(Timeline(entries: ([.now] + days).map { Entry(date: $0, todos: todos) }, policy: .atEnd))
    }
}

/// A link, or what is in it where it is drawn to a file, which cannot have links.
struct Opens<Content: View>: View {
    let address: URL
    let content: Content

    init(_ address: URL, @ViewBuilder content: () -> Content) {
        self.address = address
        self.content = content()
    }

    var body: some View {
        #if DRAW
        content
        #else
        Link(destination: address) { content }
        #endif
    }
}

// ----- How it looks -------------------------------------------------------------------------

/// macOS sets the size, and nothing else can, so the view is told it and can be drawn without.
struct SizedTodosView: View {
    @Environment(\.widgetFamily) var family
    let entry: Entry
    var body: some View { TodosView(entry: entry, family: family) }
}

struct TodosView: View {
    let entry: Entry
    let family: WidgetFamily

    var body: some View {
        let shown = family == .systemSmall ? 3 : family == .systemMedium ? 4 : 10
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text("Today").font(.headline)
                Spacer()
                Text("\(entry.due.count)").font(.title2.bold()).foregroundStyle(.tint).widgetAccentable()
            }
            if entry.todos == nil {
                Text("Open Russ.MD to see your todos").font(.callout).foregroundStyle(.secondary)
            } else if entry.due.isEmpty {
                Text("Nothing is due").font(.callout).foregroundStyle(.secondary)
            }
            ForEach(entry.due.prefix(shown), id: \.self) { todo in
                Opens( todo.open) {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Image(systemName: "square").foregroundStyle(entry.isLate(todo) ? .red : .secondary)
                        Text(todo.text).lineLimit(1)
                        if family != .systemSmall {
                            Spacer(minLength: 8)
                            Text(entry.isLate(todo) ? "Overdue" : todo.note)
                                .foregroundStyle(entry.isLate(todo) ? .red : .secondary)
                                .lineLimit(1)
                        }
                    }
                    .font(.callout)
                }
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .widgetURL(URL(string: "\(scheme)://todo"))
        .containerBackground(.background, for: .widget)
    }
}

struct AddView: View {
    let entry: Entry

    var body: some View {
        HStack(spacing: 10) {
            button("Todo", "checklist", "add-todo")
            button("Capture", "square.and.pencil", "capture")
            button("Today", "calendar", "today")
        }
        .containerBackground(.background, for: .widget)
    }

    func button(_ words: String, _ icon: String, _ opens: String) -> some View {
        Opens( URL(string: "\(scheme)://\(opens)")!) {
            VStack(spacing: 8) {
                Image(systemName: icon).font(.title2).foregroundStyle(.tint).widgetAccentable()
                Text(words).font(.callout)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 12))
        }
    }
}

// ----- What macOS is offered ----------------------------------------------------------------

struct TodosWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "todos", provider: Provider()) { SizedTodosView(entry: $0) }
            .configurationDisplayName("Today’s Todos")
            .description("The todos that are due today, and those that are late.")
            .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}

struct AddWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "add", provider: Provider()) { AddView(entry: $0) }
            .configurationDisplayName("Quick Add")
            .description("Add a todo, capture a thought or open today’s note.")
            .supportedFamilies([.systemSmall, .systemMedium])
    }
}

#if !DRAW
@main
#endif
struct Widgets: WidgetBundle {
    var body: some Widget {
        TodosWidget()
        AddWidget()
    }
}
