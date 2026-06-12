import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

public enum SyncError: Error, LocalizedError {
    case badStatus(Int)
    case noData

    public var errorDescription: String? {
        switch self {
        case .badStatus(let code): return "HTTP \(code)"
        case .noData: return "empty response"
        }
    }
}

/// Mirror of the Android Repository: oplog.jsonl on disk, replica id /
/// server URL / last-acked server version vector in UserDefaults, and
/// one-round-trip sync against POST /api/sync.
public final class Repository {
    private let defaults: UserDefaults
    private let oplogURL: URL

    public let replica: Int64

    public init(directory: URL, defaults: UserDefaults = .standard) {
        self.defaults = defaults
        self.oplogURL = directory.appendingPathComponent("oplog.jsonl")

        let existing = Int64(defaults.integer(forKey: "replica"))
        if existing != 0 {
            self.replica = existing
        } else {
            let fresh = Int64.random(in: 1..<0xFFFF_FFFF)
            defaults.set(Int(fresh), forKey: "replica")
            self.replica = fresh
        }
    }

    public var serverUrl: String {
        get { defaults.string(forKey: "server_url") ?? "http://127.0.0.1:8765" }
        set {
            var url = newValue
            while url.hasSuffix("/") { url.removeLast() }
            defaults.set(url, forKey: "server_url")
        }
    }

    private var serverVv: [Int64: Int64] {
        get {
            guard let data = defaults.string(forKey: "server_vv")?.data(using: .utf8),
                  let wire = try? OpJson.decode([String: Int64].self, from: data)
            else { return [:] }
            return OpJson.vvFromWire(wire)
        }
        set {
            let data = try? OpJson.encode(OpJson.vvToWire(newValue))
            defaults.set(data.map { String(decoding: $0, as: UTF8.self) }, forKey: "server_vv")
        }
    }

    public func loadStore() -> KStore {
        let ops: [Op]
        if let text = try? String(contentsOf: oplogURL, encoding: .utf8) {
            ops = text.split(separator: "\n")
                .filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
                .compactMap { try? OpJson.opFromLine(String($0)) }
        } else {
            ops = []
        }
        return KStore.load(replica: replica, ops: ops)
    }

    public func persist(_ store: KStore) throws {
        let lines = try store.allOps().map { try OpJson.opToLine($0) }
        let body = lines.isEmpty ? "" : lines.joined(separator: "\n") + "\n"
        try Data(body.utf8).write(to: oplogURL, options: .atomic)
    }

    /// One sync round; returns ops pulled. Throws on network errors.
    public func sync(_ store: KStore) async throws -> Int {
        let request = SyncMessage(vv: store.versionVector(), ops: store.opsSince(serverVv))

        var req = URLRequest(url: URL(string: "\(serverUrl)/api/sync")!)
        req.httpMethod = "POST"
        req.timeoutInterval = 10
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try OpJson.encode(request)

        let (data, response) = try await Self.send(req)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw SyncError.badStatus((response as? HTTPURLResponse)?.statusCode ?? -1)
        }

        let resp = try OpJson.decode(SyncMessage.self, from: data)
        let pulled = store.receive(resp.ops)
        serverVv = resp.versionVector()
        try persist(store)
        return pulled
    }

    /// dataTask + continuation instead of URLSession.data(for:) so the
    /// package also builds against older swift-corelibs-foundation on Linux.
    private static func send(_ req: URLRequest) async throws -> (Data, URLResponse) {
        try await withCheckedThrowingContinuation { cont in
            URLSession.shared.dataTask(with: req) { data, response, error in
                if let error {
                    cont.resume(throwing: error)
                } else if let data, let response {
                    cont.resume(returning: (data, response))
                } else {
                    cont.resume(throwing: SyncError.noData)
                }
            }.resume()
        }
    }
}
