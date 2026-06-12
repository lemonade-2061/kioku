import SwiftUI

@main
struct KiokuApp: App {
    @StateObject private var viewModel = KiokuViewModel()

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(viewModel)
        }
    }
}
