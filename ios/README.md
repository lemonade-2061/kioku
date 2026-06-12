# kioku iOS

SwiftUI製のiOSクライアント。Androidと同じ方針で、CRDTはFFIではなく
**Swiftでフル再実装**し、Rust実装が生成するテストベクタで収束一致を
検証する（[ARCHITECTURE.md](../ARCHITECTURE.md) 参照）。

```
ios/
├── project.yml     XcodeGen定義（.xcodeprojは生成物なのでコミットしない）
├── Kioku/          アプリ本体 (SwiftUI): 一覧・エディタ・設定・15秒ポーリング同期
└── KiokuKit/       SwiftPMパッケージ（プラットフォーム非依存）
    ├── Sources/KiokuKit/
    │   ├── Crdt.swift        kioku-coreのSwift移植 (RGA + LWW + VV)
    │   ├── OpJson.swift      serde互換のCodable (oplog.jsonl / /api/sync)
    │   └── Repository.swift  永続化 + 同期クライアント
    ├── Sources/ConformanceRunner/   Linux検証用ランナー
    └── Tests/KiokuKitTests/         XCTest版コンフォーマンステスト (Mac用)
```

## Macでのビルド

```sh
brew install xcodegen
cd ios
xcodegen generate      # Kioku.xcodeproj を生成
open Kioku.xcodeproj   # 署名チームを選んで実機/シミュレータへRun
```

- 無料のApple IDでも実機インストール可（7日で要再署名）
- 同期サーバはLAN内の平文HTTPなので、Info.plistでATSを無効化している
  （project.ymlの `NSAppTransportSecurity` 参照）
- シミュレータからホストのサーバへは `http://127.0.0.1:8765` でそのまま届く

## CRDTの検証

Macなら:

```sh
cd ios/KiokuKit && swift test
```

Linux (Nix) なら `swift test` のテスト発見が動かないため
（nixpkgsのswiftにlibIndexStoreがない）、同内容の実行ターゲットを使う:

```sh
ios/KiokuKit/test-linux.sh
```

テストベクタを再生成したら両OSのコピーへ反映する:

```sh
cargo run -p kioku-core --example gen_vectors -- testdata/crdt_vectors.json
cp testdata/crdt_vectors.json android/app/src/test/resources/
cp testdata/crdt_vectors.json ios/KiokuKit/Tests/KiokuKitTests/Resources/
```

## 実装メモ

- RGAの1要素 = Unicodeスカラ。Rustの `char` と1:1対応させるため、
  `String.unicodeScalars` を使う（Swiftの `Character` は書記素クラスタで、
  Rust側が複数要素として扱うもの（国旗・ZWJ絵文字など）を1つに
  まとめてしまい収束がズレる）
- vvのキーはワイヤ上ではJSONオブジェクトの文字列キー。Swiftの
  `[Int64: Int64]` をそのままCodableに通すとフラットな配列になるので、
  `SyncMessage` が境界で変換する
- エディタは入力停止800ms後にdiff化してCRDTへ反映（Androidと同じ）
