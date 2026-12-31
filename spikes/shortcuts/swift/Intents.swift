// The actions that Shortcuts, Spotlight and Siri are offered. Each asks Rust to do the work.
import AppIntents
import Foundation

@_silgen_name("spike_add_to_today") func rustAdd(_ text: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>?
@_silgen_name("spike_notes") func rustNotes() -> UnsafeMutablePointer<CChar>?
@_silgen_name("spike_read") func rustRead(_ rel: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>?
@_silgen_name("spike_open") func rustOpen(_ rel: UnsafePointer<CChar>)
@_silgen_name("spike_free") func rustFree(_ text: UnsafeMutablePointer<CChar>)

func taken(_ text: UnsafeMutablePointer<CChar>?) -> String? {
    guard let text else { return nil }
    defer { rustFree(text) }
    return String(cString: text)
}

struct NotDone: Error, CustomLocalizedStringResourceConvertible {
    let localizedStringResource: LocalizedStringResource = "The note could not be written"
}

struct NoteEntity: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = NoteQuery()
    let id: String
    let title: String
    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(title)", subtitle: "\(id)")
    }
}

struct NoteQuery: EntityStringQuery {
    func all() -> [NoteEntity] {
        (taken(rustNotes()) ?? "").split(separator: "\n").compactMap { line in
            let parts = line.split(separator: "\t", maxSplits: 1)
            return parts.count == 2 ? NoteEntity(id: String(parts[0]), title: String(parts[1])) : nil
        }
    }
    func entities(for identifiers: [String]) async throws -> [NoteEntity] {
        all().filter { identifiers.contains($0.id) }
    }
    func entities(matching string: String) async throws -> [NoteEntity] {
        all().filter { $0.title.localizedCaseInsensitiveContains(string) }
    }
    func suggestedEntities() async throws -> [NoteEntity] { all() }
}

struct AddToToday: AppIntent {
    static let title: LocalizedStringResource = "Add to Today’s Note"
    static let description = IntentDescription("Adds text to today’s note, under the time.")
    static let openAppWhenRun = false
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary { Summary("Add \(\.$text) to today’s note") }
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        guard let note = taken(rustAdd(text)) else { throw NotDone() }
        return .result(value: note)
    }
}

struct ReadNote: AppIntent {
    static let title: LocalizedStringResource = "Get the Text of a Note"
    static let openAppWhenRun = false
    @Parameter(title: "Note") var note: NoteEntity
    static var parameterSummary: some ParameterSummary { Summary("Get the text of \(\.$note)") }
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        guard let text = taken(rustRead(note.id)) else { throw NotDone() }
        return .result(value: text)
    }
}

struct OpenNote: AppIntent {
    static let title: LocalizedStringResource = "Open Note"
    static let openAppWhenRun = true
    @Parameter(title: "Note") var note: NoteEntity
    static var parameterSummary: some ParameterSummary { Summary("Open \(\.$note)") }
    @MainActor func perform() async throws -> some IntentResult {
        rustOpen(note.id)
        return .result()
    }
}

struct SpikeShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: AddToToday(), phrases: ["Add to today in \(.applicationName)"],
            shortTitle: "Add to Today", systemImageName: "calendar")
    }
}

/// Runs the actions inside the app, for `--try-actions`: what they do, without what macOS does
/// to get to them.
@_cdecl("spike_try_actions") public func tryActions() {
    Task {
        do {
            let add = AddToToday()
            add.text = "From an action, inside the app"
            print("add:", try await add.perform().value ?? "nothing")
            let notes = try await NoteQuery().suggestedEntities()
            print("notes:", notes.map(\.title))
            let read = ReadNote()
            read.note = notes[0]
            print("read:", (try await read.perform().value ?? "nothing").debugDescription)
        } catch {
            print("failed:", error)
        }
        exit(0)
    }
}
