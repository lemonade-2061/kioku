import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var vm: KiokuViewModel
    @Environment(\.dismiss) private var dismiss
    @State private var url = ""

    var body: some View {
        NavigationStack {
            Form {
                Section("同期サーバ") {
                    TextField("サーバURL", text: $url)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                }
            }
            .navigationTitle("設定")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("キャンセル") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("保存") {
                        vm.setServerUrl(url)
                        dismiss()
                    }
                }
            }
            .onAppear { url = vm.serverUrl }
        }
    }
}
