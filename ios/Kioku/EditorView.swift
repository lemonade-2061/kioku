import SwiftUI
import KiokuKit

struct EditorView: View {
    @EnvironmentObject private var vm: KiokuViewModel
    @Environment(\.dismiss) private var dismiss

    let noteId: String
    @State private var title: String
    @State private var text: String

    // Local copies seeded once per note (the navigationDestination
    // closure re-runs on every sync; @State survives it). Remote edits
    // land after the next open, same trade-off as the Android editor.
    init(noteId: String, initialTitle: String, initialText: String) {
        self.noteId = noteId
        _title = State(initialValue: initialTitle)
        _text = State(initialValue: initialText)
    }

    var body: some View {
        VStack(spacing: 12) {
            TextField("タイトル", text: $title)
                .font(.title3.weight(.semibold))
                .textFieldStyle(.roundedBorder)
            TextEditor(text: $text)
                .frame(maxHeight: .infinity)
        }
        .padding()
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .navigationBarTrailing) {
                Button("削除", role: .destructive) {
                    vm.deleteNote(note: noteId)
                    dismiss()
                }
            }
        }
        // Push edits into the CRDT shortly after typing pauses.
        .task(id: title + "\u{0}" + text) {
            try? await Task.sleep(for: .milliseconds(800))
            if !Task.isCancelled { flush() }
        }
        .onDisappear(perform: flush)
    }

    private func flush() {
        vm.setTitle(note: noteId, title: title)
        vm.setText(note: noteId, text: text)
    }
}
