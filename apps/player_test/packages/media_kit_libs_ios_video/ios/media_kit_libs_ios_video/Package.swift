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

let libmpvArtifactBase = "https://github.com/media-kit/libmpv-darwin-build/releases/download/v0.7.3/libmpv-xcframeworks_v0.7.3_ios-universal-video-full"
let libmpvChecksums = [
    "Ass": "f4b31859fae79afd86337fad693dd3f1a01430c95680a911490e78f3bde5d516",
    "Avcodec": "bb95e1c703665e883d113a5e7fa440841fff25f2b8d4884a34c9806862fe19a3",
    "Avfilter": "25c68da8bd7825dc6a69789dbca3ea080c43e5a3341992920595db93bc696dd0",
    "Avformat": "e6d8467fdde2b1efe0af898a454dfa0a537c98d741238f860365254b0cb22a74",
    "Avutil": "8f6d7631d59e08003d8d4f0a5d67b2190553d2524a07ab71b51e4e284d40bbfb",
    "Dav1d": "8bd0d0249a8214a27c841ea1d673096351a5a87ccb00e8dc17c7b3c6a4ce087d",
    "Freetype": "d6ec3d240a1adf6b830afc9188954aa47d8b8353f2338ea271607b15a454f8fa",
    "Fribidi": "ae54c624fd1f2d6760e16ca0fbeaf550f414ea419e3ca717cfd3a8f9d13b8433",
    "Harfbuzz": "0be9b69ee299556dccd0810cb248e54af4cf0c11dfed1d6b2e6d12e3191a04e5",
    "Mbedcrypto": "2c0f40833ec20ba5f3785dc6972e0cef2441dbb7f9c7cdbd04f2188d7cae3b82",
    "Mbedtls": "984a5df0562448103344465abffaef2b2962d0a860aba355dc66ac38c1d6f164",
    "Mbedx509": "d00462c42b2043dc8bfd354293913bede395894db10863b730d174ba45d3fb07",
    "Mpv": "946e9ab36327fefa27bcfa6e6ec92a60a48d4e8b0ab83e83b0a98939ac7374ad",
    "Png16": "919e3ea2572d24d51775dc52796ed160fe333e336d4463e453c9f466eda743c0",
    "Swresample": "e3b43c98676740e88bbbf9da635ed187c2af79991619cae3d101b9972ac0751f",
    "Swscale": "0bf76e8f71ba2c58378ff0437db516ee6476a57324b3fb6e9e8fcdc735fe07fc",
    "Uchardet": "4c2f5329d4ef92f6b7aee0c235a020dfce63332e2e675942ab09efa25251a212",
    "Xml2": "8cca60c4fc9efe3b7ac1407078662d335ec0521085f2bd1131925a09731ef516"
]
let libmpvProductTargets: [String] = ["media_kit_libs_ios_video"] + libmpvTargets

let package = Package(
    name: "media_kit_libs_ios_video",
    platforms: [
        .iOS("15.0")
    ],
    products: [
        .library(name: "media-kit-libs-ios-video", targets: libmpvProductTargets),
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
            name: "media_kit_libs_ios_video",
            dependencies: [
                .product(name: "FlutterFramework", package: "FlutterFramework")
            ] + libmpvTargets.map { framework in .target(name: framework) },
            resources: [
                .process("PrivacyInfo.xcprivacy")
            ]
        )
    ]
)
