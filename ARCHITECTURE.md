# アーキテクチャ

## 全体像

```
                      ┌──────────────────────┐
                      │  kioku-server (Axum)  │  Podman/Quadletで常駐
                      │  SQLite op log        │  POST /api/sync
                      └──────────┬───────────┘
        ┌──────────────┬────────┴───────┬────────────────┐
┌───────┴───────┐ ┌────┴─────────┐ ┌────┴───────────┐ ┌──┴─────────────┐
│ kioku CLI     │ │ Web          │ │ Android        │ │ iOS            │
│ (Rust, ureq)  │ │ (Rust→WASM)  │ │ (Kotlin再実装) │ │ (Swift再実装)  │
│ oplog.jsonl   │ │ localStorage │ │ oplog.jsonl    │ │ oplog.jsonl    │
└───────────────┘ └──────────────┘ └────────────────┘ └────────────────┘
```

全クライアントはオフラインファースト。真実は「操作(Op)の追記専用ログ」で、
メモの本文はログを再生した結果にすぎない。サーバは全レプリカのオペを
集約して配り直すだけの待ち合わせ場所で、マージロジックを一切持たない。

## CRDTの中身 (kioku-core)

### 操作モデル

すべての編集は5種類の操作に正規化される:

| Op | 意味 |
|---|---|
| `CreateNote` | メモ作成 |
| `DeleteNote` | メモ削除（トゥームストーン） |
| `SetTitle` | タイトル変更（LWWレジスタ） |
| `Insert { parent, ch }` | 文字挿入: 「parentの直後」に1文字 |
| `Remove { target }` | 文字削除（トゥームストーン） |

各Opは `OpId = (lamport, replica)` で全順序がつく。lamportクロックは
受信のたびに `max(自分, 相手)` で進むので、「後から書いた」ものが
必ず大きいIDになる。

### RGA（テキスト本体）

本文は文字単位のRGA (Replicated Growable Array)。各文字は「どの文字の
直後に挿入されたか」(parent) を覚えていて、全体はツリーになる:

- 文書順 = ツリーの深さ優先探索
- 同じparentを持つ兄弟は **OpId降順**

この2ルールだけで、並行挿入が全レプリカで同一順序に収束し、かつ
ユーザーが連続入力した文字列（前の文字をparentにしたチェーン）は
他人の編集と混ざらない（"aa" と "bb" の並行挿入は "aabb" か "bbaa" に
なり、"abab" にはならない）。

DFSは明示スタックで反復実装している。長文は深いparentチェーンに
なるため、再帰だとKotlin側(JVMのデフォルトスタック)が先に死ぬ。

### 因果性と同期

- 各レプリカは自分のOpに連番 `seq` を振る → バージョンベクター
  `{replica: 最大seq}` で「相手にない差分」だけ交換する
- 親文字がまだ届いていない `Insert` などはpendingバッファで待機し、
  依存が揃った時点で適用される。よって**配送順序は問わない**
  （テストではオペ列をシャッフルして配送している）
- 同期は `POST /api/sync` 1往復: クライアントが
  `{vv, ops: サーバが持っていないはずのオペ}` を送り、サーバが
  `{vv, ops: クライアントにない差分}` を返す

### 編集のdiff化

エディタやテキストボックスからは「変更後の全文」しか来ないので、
共通prefix/suffixを除いた中間部分を delete×N + insert×M に変換する
（`diff.rs::splice`）。Myers diffほど最小ではないが、決定的で
ポータブル、メモ用途には十分。

## 多言語実装の整合性保証

Android (JVM) と iOS はRustのkioku-coreをそのまま使えない（NDK/FFIを
避けるため）。代わりにKotlin/Swiftでフル再実装し、**Rust実装が生成する
JSONテストベクタを各移植側で再生して状態一致を検証**する:

```
cargo run -p kioku-core --example gen_vectors -- testdata/crdt_vectors.json
        │  基本ケース + LWW衝突 + 逆順配送 + シャッフル配送フューズ×5
        ▼
android/app/src/test/resources/crdt_vectors.json   → CrdtConformanceTest
ios/KiokuKit/Tests/.../crdt_vectors.json           → CrdtConformanceTests
        │  再生 → ノートID/タイトル/本文を完全照合                (Mac: swift test /
        ▼                                            Linux: test-linux.sh)
   不一致 = どこかの実装バグ
```

挿入順序のタイブレークや文字単位の扱い（KotlinはUTF-16なので
コードポイント、SwiftはCharacterが書記素クラスタなのでUnicodeスカラを
明示的に使う）など、「実装間で微妙にズレうる箇所」をテストベクタが
機械的に塞ぐ。

## 収束性のテスト

`kioku-core/tests/convergence.rs`: 3レプリカ × ランダム操作200回 ×
ランダムなペア同期を20シードで実行し、最終全交換後に全レプリカの
本文・タイトルが完全一致することを確認する。CRDTは「だいたい動く」
実装が一番怖いので、ユニットテストよりこのフューズテストを信頼の
主軸にしている。

## 既知の制約

- 認証なし: サーバに届く人は誰でも読み書きできる。LAN/VPN(Tailscale)
  内での個人利用前提。公開するならトークン認証+TLSが先
- トゥームストーンは永久に残る（オペログは追記専用）。メモ用途では
  問題にならないサイズだが、GCするならスナップショット+ログ圧縮が必要
- 同期はポーリング（クライアント15秒間隔）。リアルタイム化するなら
  サーバからのWebSocket/SSE通知を足す
