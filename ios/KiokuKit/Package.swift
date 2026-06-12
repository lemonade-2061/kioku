// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "KiokuKit",
    platforms: [
        .iOS(.v16),
        .macOS(.v13),
    ],
    products: [
        .library(name: "KiokuKit", targets: ["KiokuKit"]),
    ],
    targets: [
        .target(name: "KiokuKit"),
        // Linux検証用 (nixpkgs swiftはswift testのテスト発見が動かない)
        .executableTarget(
            name: "kioku-conformance",
            dependencies: ["KiokuKit"],
            path: "Sources/ConformanceRunner"
        ),
        .testTarget(
            name: "KiokuKitTests",
            dependencies: ["KiokuKit"],
            resources: [.copy("Resources/crdt_vectors.json")]
        ),
    ]
)
