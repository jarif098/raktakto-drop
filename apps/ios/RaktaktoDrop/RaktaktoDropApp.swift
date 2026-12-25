import SwiftUI

@main
struct RaktaktoDropApp: App {
    @StateObject private var core = RaktaktoCoreBridge.shared

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(core)
                .preferredColorScheme(.dark)
                .onAppear {
                    core.startIfNeeded()
                }
        }
    }
}
