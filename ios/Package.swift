// swift-tools-version:5.9
// The reload's decisions, built and tested with a Swift toolchain alone - no Xcode, no simulator, no machine from a
// queue:  cd ios && swift test
//
// ChatScrollPlan.swift imports nothing but Foundation on purpose. The app target is not in this package; only the file
// that answers "where should the list land" is, which is the whole point of pulling that decision out of the table.
import PackageDescription

let package = Package(
    name: "koko-reload",
    targets: [
        .target(name: "koko", path: "koko", sources: ["ChatScrollPlan.swift"]),
        .testTarget(name: "kokoTests", dependencies: ["koko"], path: "kokoTests"),
    ]
)
