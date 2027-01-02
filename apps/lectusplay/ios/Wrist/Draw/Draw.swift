import AppKit
import SwiftUI

// Draws the pages of the watch on a Mac, without a watch: apps/pack/watch.sh draw. The clock, the button in the corner and the dots belong to watchOS and are only hinted at here.
struct Screen<Inside: View>: View {
  let size: CGSize, time: String
  var corner: String?, title: String?, dot: Int?
  @ViewBuilder var inside: () -> Inside
  var body: some View {
    let small = size.width < 198
    ZStack(alignment: .topLeading) {
      Color.black
      inside()
      if !time.isEmpty { Text(time).font(.system(size: small ? 16 : 17, weight: .semibold, design: .rounded)).frame(maxWidth: .infinity, alignment: .trailing).padding(.trailing, small ? 22 : 24).padding(.top, small ? 18 : 20) }
      if let corner { let d: CGFloat = small ? 35 : 38; (corner == "x" || corner == "left" ? AnyView(Image(systemName: corner == "x" ? "xmark" : "chevron.left").font(.system(size: 15, weight: .semibold))) : AnyView(Ic(corner).frame(width: d / 2, height: d / 2))).frame(width: d, height: d).background(Hue.glass, in: Circle()).padding(small ? 11 : 12) }
      if let title { Text(title).font(.system(size: small ? 16 : 17, weight: .bold)).padding(.leading, small ? 21 : 24).padding(.top, small ? 17 : 19) }
      if let dot { VStack(spacing: 4) { ForEach(0..<2, id: \.self) { i in Capsule().fill(.white.opacity(i == dot ? 1 : 0.4)).frame(width: 5, height: i == dot ? 13 : 5) } }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing).padding(.trailing, 1.5) }
    }.foregroundStyle(.white).frame(width: size.width, height: size.height).clipShape(RoundedRectangle(cornerRadius: size.width * 0.26)).padding(8).background(.black, in: RoundedRectangle(cornerRadius: size.width * 0.3)).overlay { RoundedRectangle(cornerRadius: size.width * 0.3).strokeBorder(Color(hex: 0x55525C), lineWidth: 2) }
  }
}

@MainActor func draw() {
  let a = CommandLine.arguments
  for w in ["500", "600", "700"] { CTFontManagerRegisterFontsForURL(URL(fileURLWithPath: "\(a[1])/\(w).ttf") as CFURL, .process, nil) }
  let big = CGSize(width: 208, height: 248), little = CGSize(width: 187, height: 223)
  func model(_ s: String) -> Model { let m = Model(); Sample.show(s, m); return m }
  func lists<V: View>(_ size: CGSize, @ViewBuilder _ v: () -> V) -> some View { v().padding(.top, size.width < 198 ? 46 : 54).frame(width: size.width, height: size.height, alignment: .top).clipped() }
  func onNow(_ z: CGSize) -> AnyView { let m = model("onnow"); return AnyView(Screen(size: z, time: "20:47", title: "On now", dot: 1) { lists(z) { OnNowRows(m: m, s: Scale(z), t: m.time()) { _, r in r } } }) }
  func remote(_ s: String, _ t: String, _ z: CGSize) -> AnyView { AnyView(Screen(size: z, time: t, corner: "tv", dot: 0) { RemotePage(m: model(s)) }) }
  func channel(_ z: CGSize) -> AnyView { AnyView(Screen(size: z, time: "20:47", corner: "left") { ChannelPage(m: model("channel"), id: "a") }) }
  let b = Sample.state().bells[0], soon = Sample.day(21, 5)
  let pages: [(String, AnyView)] = [
    ("A film", remote("remote", "22:10", big)), ("A live channel", remote("live", "20:47", big)), ("Turning the crown", remote("volume", "22:10", big)),
    ("Wrist down", AnyView(remote("remote", "22:10", big).environment(\.isLuminanceReduced, true))),
    ("Which device", AnyView(Screen(size: big, time: "22:10", corner: "x") { lists(big) { DeviceRows(m: model("devices"), s: Scale(big)) } })), ("What is on", onNow(big)),
    ("One channel", channel(big)), ("No favourites", AnyView(Screen(size: big, time: "20:47", title: "On now", dot: 1) { NoFavourites(s: Scale(big)).padding(.top, 62) })),
    ("A reminder", AnyView(Screen(size: big, time: "21:05") { HStack { Mark().frame(width: 32, height: 32); Text("LectusPlay").font(.system(size: 15, weight: .semibold)) }.padding(.leading, 18).padding(.top, 14); BellLook(b: b).padding(.horizontal, 8).padding(.top, 51) })),
    ("On the watch face", AnyView(Screen(size: big, time: "20:47") { VStack(spacing: 20) { WideFace(b: b, t: Sample.day(20, 7)).frame(width: 184, height: 72); RoundFace(b: b, t: Sample.day(20, 7)).frame(width: 50, height: 50).background(Hue.deep, in: Circle()); WideFace(b: nil, t: soon).frame(width: 184, height: 50) }.padding(.top, 48).frame(maxWidth: .infinity) })),
    ("In the Smart Stack", AnyView(Screen(size: big, time: "21:05") { StackFace(b: b, t: soon) { StartSign() }.padding(.leading, 15).padding(.trailing, 12).frame(width: 194, height: 80.5).background(Hue.deep, in: RoundedRectangle(cornerRadius: 22)).padding(.top, 54).frame(maxWidth: .infinity) })),
    ("Nothing is playing", remote("nothing", "20:47", big)), ("The TV does not answer", remote("away", "20:47", big)), ("The very first start", AnyView(Screen(size: big, time: "20:47") { FirstPage() })),
    ("Remote, 42 mm", remote("remote", "22:10", little)), ("A live channel, 42 mm", remote("live", "20:47", little)), ("On now, 42 mm", onNow(little)), ("One channel, 42 mm", channel(little)),
  ]
  let sheet = VStack(spacing: 26) {
    ForEach(0..<3, id: \.self) { r in HStack(alignment: .top, spacing: 22) { ForEach(0..<6, id: \.self) { c in let p = pages[r * 6 + c]; VStack(spacing: 10) { p.1; Text(p.0).font(schibsted(15, 700)).foregroundStyle(.white) }.frame(width: 226) } } }
  }.padding(28).background(.black)
  let r = ImageRenderer(content: sheet)
  r.scale = 2
  guard let i = r.cgImage, let d = NSBitmapImageRep(cgImage: i).representation(using: .png, properties: [:]) else { print("nothing was drawn"); exit(1) }
  try! d.write(to: URL(fileURLWithPath: a[2]))
  print(a[2])
}
@main struct Draw { @MainActor static func main() { draw() } }
