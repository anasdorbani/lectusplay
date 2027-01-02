import XCTest
@testable import Wrist

private let sample = """
{"v":1,"ready":true,
 "devices":[{"id":"tv","name":"Living room","kind":"tv","sub":"Northlight","there":true,"chosen":true},{"id":"phone","name":"Your phone","kind":"phone","sub":"","there":true}],
 "now":{"title":"Northlight","sub":"","live":false,"paused":false,"at":2400,"length":5280,"told":1798857000000},
 "resume":{"id":"film-3","title":"Northlight","sub":"48 min left"},
 "on":[{"id":"c3","name":"Pitch One","shows":[{"name":"Harbour City v Northgate","from":1798855200000,"to":1798862400000},{"name":"Late Kick-off","from":1798862400000,"to":1798866000000}]}],
 "bells":[{"id":"m2","title":"Redmoor v Vale","one":"RE","two":"VA","channel":"c9","on":"Pitch Two","from":1798948800000},{"id":"m1","title":"Lakeside v Eastferry","one":"LA","two":"EA","oneColor":"#3f1d72","twoColor":"#8a3c16","channel":"c3","on":"Pitch One","from":1798861500000}]}
"""
private func at(_ ms: Double) -> Date { Date(timeIntervalSince1970: ms / 1000) }
private let told = at(1_798_857_000_000)
private var utc: Calendar { var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "UTC")!; return c }

final class StateTests: XCTestCase {
  func testReadsTheSampleOfTheDocs() {
    let s = WristState(json: sample)!
    XCTAssertTrue(s.ready)
    XCTAssertEqual(s.chosen?.name, "Living room")
    XCTAssertEqual(s.now?.length, 5280)
    XCTAssertEqual(s.resume?.id, "film-3")
    XCTAssertEqual(s.bells.map(\.id), ["m1", "m2"], "the soonest first")
    XCTAssertEqual(s.channel("c9")?.name, "Pitch Two", "the channel of a reminder, which is no favourite")
  }

  func testWhatIsMissingMeansNothing() {
    XCTAssertEqual(WristState(json: "{}"), WristState())
    XCTAssertNil(WristState(json: "no"))
    let s = WristState(json: #"{"ready":1,"now":{"title":"A"},"on":[7,{"id":"x"}],"devices":"?"}"#)!
    XCTAssertEqual(s.now?.part(told), nil)
    XCTAssertEqual(s.now?.under(told), "")
    XCTAssertEqual(s.on.map(\.id), ["x"])
    XCTAssertNil(s.chosen)
  }

  func testThePlaceGoesOnByItself() {
    var n = WristState(json: sample)!.now!
    XCTAssertEqual(n.under(told), "48 min left")
    XCTAssertEqual(n.place(told.addingTimeInterval(60)), 2460)
    XCTAssertEqual(n.under(told.addingTimeInterval(9999)), "At the end")
    XCTAssertEqual(n.part(told.addingTimeInterval(9999)), 1)
    XCTAssertEqual(n.place(told.addingTimeInterval(-50)), 2400, "a clock that is behind does not wind back")
    n.paused = true
    XCTAssertEqual(n.place(told.addingTimeInterval(600)), 2400)
    n.sub = "S1 E2, Fog warning"
    XCTAssertEqual(n.under(told), "S1 E2, 48 min left")
    n.length = 9000; n.sub = ""
    XCTAssertEqual(n.under(told), "1 h 50 min left")
  }

  func testALiveProgramme() {
    let from = at(1_798_855_200_000), to = at(1_798_862_400_000)
    let n = WristState.Now(title: "Harbour City v Northgate", sub: "Pitch One", live: true, paused: false, at: 1800, length: 7200, told: told)
    XCTAssertEqual(n.under(told.addingTimeInterval(300)), "Pitch One, until \(clock(to))")
    var s = WristState(json: sample)!
    s.now = n
    XCTAssertEqual(s.playing?.id, "c3")
    XCTAssertEqual(s.on[0].show(from)?.name, "Harbour City v Northgate")
    XCTAssertEqual(s.on[0].show(to)?.name, "Late Kick-off")
    XCTAssertNil(s.on[0].show(at(1_798_866_000_000)))
    XCTAssertEqual(s.on[0].show(from)!.part(at(1_798_858_800_000)), 0.5)
  }

  func testWordsOfAReminder() {
    let b = WristState(json: sample)!.bells[0] // 1 January 2027, 03:45 UTC
    func w(_ s: Double) -> String { b.words(b.from.addingTimeInterval(-s), utc) }
    XCTAssertEqual(w(600), "In 10 min")
    XCTAssertEqual(w(599), "In 10 min")
    XCTAssertEqual(w(1), "In 1 min")
    XCTAssertEqual(w(0), "Now")
    XCTAssertEqual(w(3601), clock(b.from, utc))
    XCTAssertEqual(w(86400), "Tomorrow \(clock(b.from, utc))")
    XCTAssertTrue(w(3 * 86400).hasSuffix(" " + clock(b.from, utc)))
  }

  func testWhatTheFaceShowsAndWhen() {
    let s = WristState(json: sample)!, b = s.bells[0]
    XCTAssertEqual(s.bell(b.from.addingTimeInterval(800))?.id, "m1")
    XCTAssertEqual(s.bell(b.from.addingTimeInterval(901))?.id, "m2")
    XCTAssertNil(s.bell(s.bells[1].from.addingTimeInterval(901)))
    let l = s.moments(from: b.from.addingTimeInterval(-600))
    XCTAssertEqual(l, l.sorted())
    XCTAssertEqual(l.first, b.from.addingTimeInterval(-600))
    XCTAssertTrue(l.contains(b.from) && l.contains(b.from.addingTimeInterval(900)))
    XCTAssertLessThanOrEqual(l.count, 120)
  }

  func testTheNotificationOfThePhone() {
    let b = WristState.Bell(payload: #"bell {"id":"m1","title":"Lakeside v Eastferry","one":"LA","two":"EA","channel":"c3","on":"Pitch One","from":1798861500000}"#)
    XCTAssertEqual(b?.channel, "c3"); XCTAssertEqual(b?.duel, true)
    XCTAssertNil(WristState.Bell(payload: "a1b2c3"))
  }

  func testAPressShowsAtOnce() {
    let s = WristState(json: sample)!, t = told.addingTimeInterval(100)
    let p = s.after(Ask("pause"), t)
    XCTAssertEqual(p.now?.paused, true); XCTAssertEqual(p.now?.at, 2500)
    XCTAssertEqual(p.after(Ask("pause"), t.addingTimeInterval(50)).now?.at, 2500)
    XCTAssertEqual(s.after(Ask("on"), t).now?.at, 2510)
    XCTAssertEqual(s.after(Ask("device", "phone"), t).chosen?.id, "phone")
    XCTAssertNil(s.after(Ask("device", "phone"), t).now)
    XCTAssertEqual(s.after(Ask("device", "gone"), t), s)
  }

  func testWordsThere() {
    XCTAssertEqual(Ask("watch", "c3").json, #"{"do":"watch","id":"c3"}"#)
    XCTAssertEqual(Ask(json: #"{"do":"pause"}"#), Ask("pause"))
    XCTAssertNil(Ask(json: "{}"))
    let a = Answer(json: Answer(ok: false, said: "No", state: ["v": 1]).json)
    XCTAssertEqual(a?.said, "No"); XCTAssertEqual(a?.ok, false); XCTAssertNotNil(a?.state)
  }
}

/// A TV that remembers what it was asked.
private final class FakeTV {
  var asked: [(String, [String: Any])] = [], status = 200, gone = false, said = ""
  var state: [String: Any] = ["vol": true, "now": ["title": "Northlight", "sub": "", "live": false, "paused": true, "pos": 2500, "len": 5280]]
  var hand: TVHand {
    TVHand(post: { [self] path, what in
      if gone { throw URLError(.timedOut) }
      asked.append((path, what))
      let o: Any
      switch path {
      case "/state": o = state
      case "/home": o = ["going": [["key": "1:5", "title": "The Far Tide", "sub": "12 min left"]]]
      case "/find": o = ["groups": [["name": "Movies", "items": [["key": "1:1", "title": "Pitch One", "live": false]]], ["name": "Channels", "items": [["key": "0:8", "title": "Pitch One HD", "live": true], ["key": "0:9", "title": "Pitch One", "live": true]]]]]
      default: return (status, Data(said.utf8))
      }
      return (status, try JSONSerialization.data(withJSONObject: o))
    }, wait: { _ in }, clock: { told })
  }
  var done: [String] { asked.filter { $0.0 == "/do" }.map { written($0.1) } }
}

final class TVTests: XCTestCase {
  private let state = parsed(sample)!

  func testKeys() async {
    let tv = FakeTV()
    for w in ["pause", "louder", "quieter", "next", "before", "back", "on", "look"] { _ = await tv.hand.run(Ask(w), state) }
    XCTAssertEqual(tv.done, [#"{"key":"playpause","what":"key"}"#, #"{"key":"louder","what":"key"}"#, #"{"key":"quieter","what":"key"}"#, #"{"key":"next","what":"key"}"#, #"{"key":"prev","what":"key"}"#, #"{"to":2390,"what":"seek"}"#, #"{"to":2410,"what":"seek"}"#])
  }

  func testTheStateComesBack() async {
    let r = await FakeTV().hand.run(Ask("pause"), state)
    XCTAssertTrue(r.answer.ok)
    let s = WristState(r.answer.state!)
    XCTAssertEqual(s.now?.paused, true); XCTAssertEqual(s.now?.at, 2500); XCTAssertEqual(s.on.count, 1)
  }

  func testAChannelIsFoundByItsName() async {
    let tv = FakeTV()
    tv.state["now"] = ["title": "Pitch One", "sub": "Harbour City v Northgate, until 21:00", "live": true, "paused": false, "pos": 4, "len": 0]
    let r = await tv.hand.run(Ask("watch", "c3"), state)
    XCTAssertEqual(tv.done, [#"{"key":"0:9","what":"play"}"#])
    let s = WristState(r.answer.state!)
    XCTAssertEqual(s.now?.title, "Harbour City v Northgate"); XCTAssertEqual(s.now?.sub, "Pitch One"); XCTAssertEqual(s.now?.at, 1800); XCTAssertEqual(s.now?.length, 7200)
    XCTAssertEqual(s.playing?.id, "c3")
  }

  func testAChannelTheTVDoesNotHave() async {
    let tv = FakeTV(), r = await tv.hand.run(Ask("watch", "c9"), state)
    XCTAssertFalse(r.answer.ok); XCTAssertEqual(r.answer.said, "Pitch Two is not on this TV."); XCTAssertEqual(tv.done, [])
    XCTAssertNotNil(r.answer.state?["now"], "the TV goes on as it was")
  }

  func testAChannelWithoutAGuide() {
    let s = WristState(TVHand.merged(["now": ["title": "Channel Nine", "sub": "", "live": true]], nil, into: state, told))
    XCTAssertEqual(s.now?.title, "Channel Nine"); XCTAssertEqual(s.now?.sub, ""); XCTAssertNil(s.now?.part(told))
  }

  func testNothingPlays() async {
    let tv = FakeTV()
    tv.state = ["vol": true, "last": "The Far Tide"]
    let s = WristState(await tv.hand.run(Ask("look"), state).answer.state!)
    XCTAssertNil(s.now); XCTAssertEqual(s.resume?.id, "1:5")
    _ = await tv.hand.run(Ask("resume", "1:5"), state)
    XCTAssertEqual(tv.done, [#"{"key":"1:5","what":"resume"}"#])
  }

  func testTheTVSaysNo() async {
    let tv = FakeTV()
    tv.said = "Choose on the TV first."
    let r = await tv.hand.run(Ask("pause"), state)
    XCTAssertFalse(r.answer.ok); XCTAssertEqual(r.answer.said, "Choose on the TV first.")
    tv.said = ""; tv.state["vol"] = false
    let v = await tv.hand.run(Ask("louder"), state)
    XCTAssertFalse(v.answer.ok)
  }

  func testTheTVIsAwayOrForgotUs() async {
    let tv = FakeTV()
    tv.gone = true
    let r = await tv.hand.run(Ask("pause"), state)
    XCTAssertFalse(r.answer.ok); XCTAssertFalse(r.forget)
    XCTAssertEqual(WristState(r.answer.state!).chosen?.there, false); XCTAssertNil(r.answer.state?["now"])
    tv.gone = false; tv.status = 403
    let f = await tv.hand.run(Ask("pause"), state)
    XCTAssertTrue(f.forget)
  }

  func testChoosing() {
    let s = TVHand.choosing("phone", state)!
    XCTAssertEqual(WristState(s).chosen?.id, "phone"); XCTAssertNil(s["now"])
    XCTAssertNil(TVHand.choosing("gone", state))
    XCTAssertNotNil(TVHand.choosing("tv", state)?["now"])
  }
}
