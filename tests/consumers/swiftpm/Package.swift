// swift-tools-version: 5.9
// Fresh SwiftPM consumer fixture importing `RavzCore` from root `Package.swift` (`§17.3`).

import PackageDescription

let package = Package(
    name: "RavzConsumerSwiftPM",
    platforms: [.iOS(.v16), .macOS(.v13)],
    dependencies: [
        .package(path: "../../..")
    ],
    targets: [
        .executableTarget(
            name: "ConsumerSmoke",
            dependencies: [
                .product(name: "RavzCore", package: "RavzSDK")
            ],
            path: "Sources/ConsumerSmoke"
        )
    ]
)
