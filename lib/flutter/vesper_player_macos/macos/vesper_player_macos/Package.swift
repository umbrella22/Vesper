// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "vesper_player_macos",
    platforms: [.macOS(.v12)],
    products: [.library(name: "vesper-player-macos", targets: ["vesper_player_macos"])],
    dependencies: [.package(name: "FlutterFramework", path: "../FlutterFramework")],
    targets: [
        .binaryTarget(name: "VesperDesktop", path: "VesperDesktop.xcframework.zip"),
        .target(name: "vesper_player_macos", dependencies: [
            "VesperDesktop", .product(name: "FlutterFramework", package: "FlutterFramework")
        ])
    ]
)
