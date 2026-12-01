// swift-tools-version: 5.9
// Root SwiftPM manifest (`Phase 4 §5`, `§14.3`, `ADR-S05`, `ADR-B05`).
//
// Development mode resolves the locally built XCFramework at `dist/ios/RavzCoreFFI.xcframework`
// produced by `./tools/build/build-xcframework.sh`.
// Release distribution (Phase 11) switches `RavzCoreFFI` to `.binaryTarget(name:url:checksum:)`
// without changing the `RavzCore` Swift module API. Never published in Phase 4 (`§25.8`).

import PackageDescription

let package = Package(
    name: "RavzSDK",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    products: [
        .library(
            name: "RavzCore",
            targets: ["RavzCore"]
        )
    ],
    targets: [
        .binaryTarget(
            name: "RavzCoreFFI",
            path: "dist/ios/RavzCoreFFI.xcframework"
        ),
        .target(
            name: "RavzCore",
            dependencies: ["RavzCoreFFI"],
            path: "native/ios/Sources/RavzCore",
            resources: [
                .copy("PrivacyInfo.xcprivacy")
            ]
        ),
        .testTarget(
            name: "RavzCoreConformanceTests",
            dependencies: ["RavzCore"],
            path: "tests/conformance/ios"
        )
    ]
)
