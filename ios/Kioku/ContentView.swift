import SwiftUI
import KiokuKit

struct ContentView: View {
    @EnvironmentObject private var vm: KiokuViewModel
    @State private var path: [String] = []
    @State private var showSettings = false

    var body: some View {
        NavigationStack(path: $path) {
            List {
                if !vm.syncStatus.isEmpty {
                    Text(vm.syncStatus)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .listRowSeparator(.hidden)
                }
                ForEach(vm.notes) { note in
                    NavigationLink(value: note.id) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(note.title.isEmpty ? "(無題)" : note.title)
                                .font(.headline)
                            if let preview = note.text.split(separator: "\n").first,
                               !preview.isEmpty {
                                Text(preview)
                                    .font(.footnote)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                            }
                        }
                    }
                }
            }
            .listStyle(.plain)
            .navigationTitle("kioku 記")
            .navigationDestination(for: String.self) { id in
                let note = vm.notes.first { $0.id == id }
                EditorView(
                    noteId: id,
                    initialTitle: note?.title ?? "",
                    initialText: note?.text ?? ""
                )
            }
            .toolbar {
                ToolbarItem(placement: .navigationBarLeading) {
                    Button("設定") { showSettings = true }
                }
                ToolbarItem(placement: .navigationBarTrailing) {
                    Button("同期") {
                        Task { await vm.sync() }
                    }
                }
                ToolbarItem(placement: .bottomBar) {
                    Button {
                        path.append(vm.createNote(title: ""))
                    } label: {
                        Label("新規メモ", systemImage: "square.and.pencil")
                            .labelStyle(.titleAndIcon)
                    }
                    .buttonStyle(.borderedProminent)
                }
            }
        }
        .sheet(isPresented: $showSettings) {
            SettingsView()
        }
        // Sync on launch and periodically while the app is open.
        .task {
            while !Task.isCancelled {
                await vm.sync()
                try? await Task.sleep(for: .seconds(15))
            }
        }
    }
}
