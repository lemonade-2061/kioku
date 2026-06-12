import Foundation
import KiokuKit

// Linux検証用ランナー。nixpkgsのswiftはlibIndexStoreを欠いていて
// `swift test` のテスト発見が動かないため、XCTestと同じ検証を
// 実行可能ターゲットとしても持つ (Macでは `swift test` を使う)。
//
//   swift run kioku-conformance ../../testdata/crdt_vectors.json

struct Vectors: Decodable {
    let cases: [Case]
}

struct Case: Decodable {
    let name: String
    let ops: [Op]
    let expected: [Expected]
}

struct Expected: Decodable {
    let id: String
    let title: String
    let text: String
}

var failures = 0

func expect(_ cond: Bool, _ message: @autoclosure () -> String) {
    if !cond {
        failures += 1
        print("FAIL: \(message())")
    }
}

func expectEqual<T: Equatable>(_ a: T, _ b: T, _ label: @autoclosure () -> String) {
    if a != b {
        failures += 1
        print("FAIL: \(label())\n  actual:   \(a)\n  expected: \(b)")
    }
}

// ---- 1. Rustベクタの再生 ----

let args = CommandLine.arguments
guard args.count == 2 else {
    print("usage: kioku-conformance <crdt_vectors.json>")
    exit(2)
}
let vectors = try OpJson.decode(Vectors.self, from: Data(contentsOf: URL(fileURLWithPath: args[1])))
expect(vectors.cases.count >= 10, "expected at least 10 vector cases, got \(vectors.cases.count)")

for c in vectors.cases {
    let store = KStore(replica: 0xFFFF)
    store.receive(c.ops)
    expectEqual(store.pendingCount(), 0, "\(c.name): ops stuck in pending buffer")

    let actual = store.summaries()
    expectEqual(actual.count, c.expected.count, "\(c.name): note count")
    for (exp, act) in zip(c.expected, actual) {
        expectEqual(act.id, exp.id, "\(c.name): note id")
        expectEqual(act.title, exp.title, "\(c.name): title")
        expectEqual(act.text, exp.text, "\(c.name): text")
    }
}
print("replayed \(vectors.cases.count) vector cases")

// ---- 2. JSONラウンドトリップ (oplog.jsonl相当) ----

do {
    let store = KStore(replica: 7)
    let note = store.createNote(title: "ノート")
    store.setText(note: note, newText: "こんにちは 🍙 world")
    store.setText(note: note, newText: "こんにちは 🍙 swift")
    store.deleteAt(note: note, pos: 0)

    let lines = try store.allOps().map { try OpJson.opToLine($0) }
    let reloaded = KStore.load(replica: 7, ops: try lines.map { try OpJson.opFromLine($0) })
    expectEqual(reloaded.text(note: note), store.text(note: note), "roundtrip: text differs")
    expectEqual(reloaded.text(note: note), "んにちは 🍙 swift", "roundtrip: scalar deleteAt")
}

// ---- 3. serde互換のワイヤ形式 ----

do {
    let store = KStore(replica: 7)
    let note = store.createNote(title: "t")
    store.setText(note: note, newText: "a")

    let data = try OpJson.encode(SyncMessage(vv: store.versionVector(), ops: store.allOps()))
    let obj = try JSONSerialization.jsonObject(with: data) as! [String: Any]

    let vv = obj["vv"] as? [String: Any] ?? [:]
    expect((vv["7"] as? NSNumber)?.int64Value == 3, "wire: vv must be {\"7\":3}, got \(vv)")

    let ops = obj["ops"] as? [[String: Any]] ?? []
    expectEqual(ops.count, 3, "wire: ops count")
    let insert = ops[2]["kind"] as? [String: Any] ?? [:]
    expectEqual(insert["type"] as? String ?? "", "insert", "wire: kind tag")
    expect(insert["parent"] is NSNull, "wire: first insert's parent must be an explicit null")
}

// ---- 4. 2ストアの収束 ----

do {
    let a = KStore(replica: 1)
    let b = KStore(replica: 2)

    let note = a.createNote(title: "共有")
    a.setText(note: note, newText: "hello")
    b.receive(a.opsSince([:]))
    expectEqual(b.text(note: note), "hello", "sync: initial transfer")

    a.setText(note: note, newText: "hello rust")
    b.setText(note: note, newText: "hello swift")
    b.receive(a.opsSince(b.versionVector()))
    a.receive(b.opsSince(a.versionVector()))

    expectEqual(a.text(note: note), b.text(note: note), "sync: concurrent edits diverged")
    expect(a.summaries() == b.summaries(), "sync: summaries diverged")
}

if failures > 0 {
    print("\(failures) failure(s)")
    exit(1)
}
print("all conformance checks passed")
