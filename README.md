# kioku 記

CRDTで同期するオフラインファーストのメモアプリ。
CLI・Web・Android・iOSのどこで編集しても、ネットがなくても動き、
つながったときに**編集が衝突していても自動マージ**される。

| クライアント | 実装 |
|---|---|
| CLI `kioku` | Rust ([kioku-cli](kioku-cli/)) |
| Web | Rust→WASM + 素のJS ([kioku-wasm](kioku-wasm/), [static](static/)) |
| Android | Kotlin + Jetpack Compose、CRDTを再実装 ([android](android/)) |
| iOS | Swift + SwiftUI、CRDTを再実装 ([ios](ios/)) |
| 同期サーバ | Axum + SQLite ([kioku-server](kioku-server/)) |

心臓部のCRDT（文字単位RGA + LWW + バージョンベクター同期）は
[kioku-core](kioku-core/) にあり、CLI・サーバ・WebはこのRustクレートを共有。
Android (Kotlin) と iOS (Swift) の再実装は、Rust側が生成するテストベクタで
収束一致を検証している。
設計の詳細は **[ARCHITECTURE.md](ARCHITECTURE.md)** を参照。

## ビルドと起動

必要なもの: Rust 1.80+、（Webを触るなら）wasm-pack、（Androidは）JDK 17 + Android SDK 35 + Gradle 8.11+

```sh
# サーバ + Web
wasm-pack build kioku-wasm --target web --out-dir ../static/pkg --no-typescript
cargo run -p kioku-server            # http://localhost:8765 でWeb UIも配信

# CLI
cargo install --path kioku-cli
kioku new "買い物" -m "牛乳"
kioku list / cat / edit / rm / title / status
kioku sync                           # サーバURLは ~/.config/kioku/config.json

# Android
cd android && gradle assembleDebug
# USB接続中は: adb reverse tcp:8765 tcp:8765 で端末からPCのサーバに届く

# iOS（Macが必要。詳細は ios/README.md）
cd ios && xcodegen generate && open Kioku.xcodeproj
```

## コンテナ運用（Podman / Quadlet）

```sh
podman build -t kioku-server .
podman run -d --name kioku -p 8765:8765 -v kioku-data:/data kioku-server
```

常駐させるなら [deploy/kioku.container](deploy/kioku.container) を
`~/.config/containers/systemd/` に置いて `systemctl --user daemon-reload &&
systemctl --user start kioku`（Quadlet）。`loginctl enable-linger` で
ブート時自動起動になる。セットアップ一式は [deploy/setup.sh](deploy/setup.sh)。

## テスト

```sh
cargo test
# └ 単体テスト + 収束フューズテスト（3レプリカ×ランダム200操作×20シード）

cargo run -p kioku-core --example gen_vectors -- testdata/crdt_vectors.json
cp testdata/crdt_vectors.json android/app/src/test/resources/
cp testdata/crdt_vectors.json ios/KiokuKit/Tests/KiokuKitTests/Resources/
cd android && gradle test
# └ Kotlin実装がRust実装と同一状態に収束することをベクタ再生で検証

ios/KiokuKit/test-linux.sh        # Macなら: cd ios/KiokuKit && swift test
# └ Swift実装も同様にベクタ再生で検証（LinuxではNix経由でSwiftを取得）
```

## 制約（個人利用前提）

- 認証なし。LAN内かTailscale等のプライベート網で使う
- 同期はポーリング（15秒間隔 or 手動）。リアルタイムではない
