// swift-tools-version: 5.9
// The swift-tools-version declares the minimum version of Swift required to build this package.

import PackageDescription

let libmpvTargets = [
    "Ass",
    "Avcodec",
    "Avfilter",
    "Avformat",
    "Avutil",
    "Dav1d",
    "Freetype",
    "Fribidi",
    "Harfbuzz",
    "Mbedcrypto",
    "Mbedtls",
    "Mbedx509",
    "Mpv",
    "Png16",
    "Swresample",
    "Swscale",
    "Uchardet",
    "Xml2"
]

let libmpvArtifactBase = "https://github.com/media-kit/libmpv-darwin-build/releases/download/v0.7.3/libmpv-xcframeworks_v0.7.3_macos-universal-video-full"
let libmpvChecksums = [
    "Ass": "6a534d7d3938f1f90c93ae8194a78c6bcb341e5b02067c0e53c19caef837b953",
    "Avcodec": "86ba96f1df35e1970580d791b93fc601cc1eb6880e8b470e37c5bf4c160a2156",
    "Avfilter": "1139e8522cd7ecf62c651100e1f5e71c8c9040158ae3c24e8cc0189089e41af2",
    "Avformat": "fd5c2ab911e8e76753d1a05ebe4157b45bf61bf0847467b958bd0d7f80137c52",
    "Avutil": "17f5f492beae722531a208603d987960209f8c7988b00aa6d8843f814cb16fd1",
    "Dav1d": "db604e96d9644f70c86a8ac79b5028f2dda428f92534f66a0e28366bfbfd9f06",
    "Freetype": "1e1a47625e7f1e60e679cacc5a3d5f3280ce668e4698db7dc4eb4754d750ab68",
    "Fribidi": "d973fc58b0b59bfbdfa31f901dd8c9dd229bc2754a3f35e770119ad663ca9f65",
    "Harfbuzz": "099d59b9e08ce7582b9a147920cc57670ebc38c47999be1ae2f2b078706c9873",
    "Mbedcrypto": "03eb65920d62370d3dcefdce20dca5bf833ffd2b9dbb11b8a62a94d74e4ed97a",
    "Mbedtls": "bf171b34332e1b848de5b27c106cd9a592d4910ea4204e3cfdcc3f2a2ef0384a",
    "Mbedx509": "b62519457834d0f1522564b8e3a1ebd562aa8288b662af734d2ded6eb19528ad",
    "Mpv": "e45674bf6769ce1894f547d650ecd766d4d7d8c425a5f57ab47cf79e39dc45e9",
    "Png16": "66f50cf80eadd771ac83ae99fd3fff4d08e74c4ea4d0ada627915ee54c0c85e1",
    "Swresample": "928e8b57b7f354526de0d936d83efa4f9e0db84541c1cd066e53d6187ee440e9",
    "Swscale": "e99be3250ebd677d61318aa86bdca488893922739ea423d3ce67cd3022aa3fec",
    "Uchardet": "ce3d6c3e85de1cb5be51e81201e243eac2af983d8f2626554b1b0c9ccd758e8b",
    "Xml2": "40bfcf6f5f45e81518f830b0e56dab3ef65ccf51883f1e95f68a420fccd71a22"
]
let libmpvProductTargets: [String] = ["media_kit_libs_macos_video"] + libmpvTargets

let package = Package(
    name: "media_kit_libs_macos_video",
    platforms: [
        .macOS("12.0")
    ],
    products: [
        .library(name: "media-kit-libs-macos-video", targets: libmpvProductTargets),
        .library(name: "Mpv", targets: ["Mpv"])
    ],
    dependencies: [
        .package(name: "FlutterFramework", path: "../FlutterFramework")
    ],
    targets: libmpvTargets.map { framework in
        .binaryTarget(
            name: framework,
            url: "\(libmpvArtifactBase)_\(framework).zip",
            checksum: libmpvChecksums[framework]!
        )
    } + [
        .target(
            name: "media_kit_libs_macos_video",
            dependencies: [
                .product(name: "FlutterFramework", package: "FlutterFramework")
            ] + libmpvTargets.map { framework in .target(name: framework) },
            resources: [
                .process("PrivacyInfo.xcprivacy")
            ]
        )
    ]
)
