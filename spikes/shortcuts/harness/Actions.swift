// Runs the test app's actions as Shortcuts would, and prints what they give back. It uses
// Xcode's AppIntentsTesting, so nothing is put in anybody's Shortcuts library.
import AppIntents
import AppIntentsTesting
import Foundation
import XCTest

final class Actions: XCTestCase {
    let app = IntentDefinitions(bundleIdentifier: "md.russ.spike.Shortcuts")

    func timed<T>(_ what: String, _ work: () async throws -> T) async throws -> T {
        let began = Date()
        do {
            let done = try await work()
            print(">> \(what): \(done), \(String(format: "%.2f", Date().timeIntervalSince(began))) s")
            return done
        } catch {
            print(">> \(what) FAILED: \(error)")
            throw error
        }
    }

    func testAdd() async throws {
        let text = ProcessInfo.processInfo.environment["SPIKE_TEXT"] ?? "From an action"
        _ = try await timed("add") { () -> String in
            try await app.intents["AddToToday"].makeIntent(text: text).run().value
        }
    }

    func testNotes() async throws {
        _ = try await timed("notes") {
            try await app.entities["NoteEntity"].suggestedEntities().map(\.identifier.instanceIdentifier)
        }
    }

    func testRead() async throws {
        let note = app.entities["NoteEntity"].makeReference(identifier: "Project kickoff.md")
        _ = try await timed("read") { () -> String in
            try await app.intents["ReadNote"].makeIntent(note: note).run().value
        }
    }

    func testOpen() async throws {
        let note = app.entities["NoteEntity"].makeReference(identifier: "Project kickoff.md")
        _ = try await timed("open") {
            try await app.intents["OpenNote"].makeIntent(note: note).run()
            return "done"
        }
    }
}
