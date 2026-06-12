import Foundation

/// Codable mapping that mirrors serde's output for the Rust types
/// exactly:
///   Op     -> {"id":{"lamport":1,"replica":2},"seq":1,"note":"...","kind":{...}}
///   OpKind -> internally tagged: {"type":"insert","parent":null,"ch":"a"}
///   vv     -> integer keys become JSON object string keys: {"1":5}
extension OpKind: Codable {
    private enum CodingKeys: String, CodingKey {
        case type, title, parent, ch, target
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "create_note":
            self = .createNote
        case "delete_note":
            self = .deleteNote
        case "set_title":
            self = .setTitle(title: try c.decode(String.self, forKey: .title))
        case "insert":
            self = .insert(
                parent: try c.decodeIfPresent(OpId.self, forKey: .parent),
                ch: try c.decode(String.self, forKey: .ch)
            )
        case "remove":
            self = .remove(target: try c.decode(OpId.self, forKey: .target))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown op kind: \(type)")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .createNote:
            try c.encode("create_note", forKey: .type)
        case .deleteNote:
            try c.encode("delete_note", forKey: .type)
        case .setTitle(let title):
            try c.encode("set_title", forKey: .type)
            try c.encode(title, forKey: .title)
        case .insert(let parent, let ch):
            try c.encode("insert", forKey: .type)
            // serde writes None as an explicit null
            if let parent {
                try c.encode(parent, forKey: .parent)
            } else {
                try c.encodeNil(forKey: .parent)
            }
            try c.encode(ch, forKey: .ch)
        case .remove(let target):
            try c.encode("remove", forKey: .type)
            try c.encode(target, forKey: .target)
        }
    }
}

extension Op: Codable {
    private enum CodingKeys: String, CodingKey {
        case id, seq, note, kind
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try c.decode(OpId.self, forKey: .id),
            seq: try c.decode(Int64.self, forKey: .seq),
            note: try c.decode(String.self, forKey: .note),
            kind: try c.decode(OpKind.self, forKey: .kind)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(seq, forKey: .seq)
        try c.encode(note, forKey: .note)
        try c.encode(kind, forKey: .kind)
    }
}

/// Request and response of POST /api/sync share one shape.
/// vv keys stay String on the wire — Swift would encode an
/// [Int64: Int64] dictionary as a flat JSON array, not an object.
public struct SyncMessage: Codable {
    public var vv: [String: Int64]
    public var ops: [Op]

    public init(vv: [Int64: Int64], ops: [Op]) {
        self.vv = OpJson.vvToWire(vv)
        self.ops = ops
    }

    public func versionVector() -> [Int64: Int64] {
        OpJson.vvFromWire(vv)
    }
}

public enum OpJson {
    private static let encoder = JSONEncoder()
    private static let decoder = JSONDecoder()

    public static func vvToWire(_ vv: [Int64: Int64]) -> [String: Int64] {
        Dictionary(uniqueKeysWithValues: vv.map { (String($0.key), $0.value) })
    }

    public static func vvFromWire(_ vv: [String: Int64]) -> [Int64: Int64] {
        Dictionary(uniqueKeysWithValues: vv.map { (Int64($0.key)!, $0.value) })
    }

    /// One op as a single JSON line (JSONEncoder is compact by default).
    public static func opToLine(_ op: Op) throws -> String {
        String(decoding: try encoder.encode(op), as: UTF8.self)
    }

    public static func opFromLine(_ line: String) throws -> Op {
        try decoder.decode(Op.self, from: Data(line.utf8))
    }

    public static func encode<T: Encodable>(_ value: T) throws -> Data {
        try encoder.encode(value)
    }

    public static func decode<T: Decodable>(_ type: T.Type, from data: Data) throws -> T {
        try decoder.decode(type, from: data)
    }
}
