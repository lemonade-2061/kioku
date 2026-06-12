import Foundation
import KiokuKit

@MainActor
final class KiokuViewModel: ObservableObject {
    @Published private(set) var notes: [NoteSummary] = []
    @Published private(set) var syncStatus = ""
    @Published private(set) var serverUrl: String

    private let repo: Repository
    private let store: KStore

    init() {
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        repo = Repository(directory: docs)
        store = repo.loadStore()
        serverUrl = repo.serverUrl
        notes = store.summaries()
    }

    private func refresh() {
        notes = store.summaries()
    }

    private func mutate(_ block: (KStore) -> Void) {
        block(store)
        try? repo.persist(store)
        refresh()
    }

    func createNote(title: String) -> String {
        var id = ""
        mutate { id = $0.createNote(title: title) }
        return id
    }

    func setText(note: String, text: String) {
        if store.contains(note: note) && store.text(note: note) != text {
            mutate { $0.setText(note: note, newText: text) }
        }
    }

    func setTitle(note: String, title: String) {
        if store.contains(note: note) {
            mutate { $0.setTitle(note: note, title: title) }
        }
    }

    func deleteNote(note: String) {
        if store.contains(note: note) {
            mutate { $0.deleteNote(note: note) }
        }
    }

    func setServerUrl(_ url: String) {
        repo.serverUrl = url
        serverUrl = repo.serverUrl
    }

    func sync() async {
        syncStatus = "同期中…"
        do {
            let pulled = try await repo.sync(store)
            refresh()
            syncStatus = "同期完了（\(pulled)件受信）"
        } catch {
            syncStatus = "同期失敗: \(error.localizedDescription)"
        }
    }
}
