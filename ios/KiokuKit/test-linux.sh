#!/usr/bin/env bash
# Linux (Nix) でコンフォーマンスチェックを実行する。
# Macなら普通に `swift test` でよい。
#
# nixpkgsのswiftはツールチェーン一式が分割パッケージで、corelibsの
# モジュール/ヘッダ/ライブラリのパスを手で渡す必要がある。さらに
# libIndexStore.so が欠けていて `swift test` のテスト発見が動かない
# ため、XCTestではなく kioku-conformance 実行ターゲットを走らせる。
set -euo pipefail
cd "$(dirname "$0")"

NIXFLAGS=(--extra-experimental-features "nix-command flakes")

resolve() { nix "${NIXFLAGS[@]}" build --no-link --print-out-paths "$1"; }

F=$(resolve 'nixpkgs#swiftPackages.Foundation')
FD=$(resolve 'nixpkgs#swiftPackages.Foundation^dev' | grep -- -dev)
D=$(resolve 'nixpkgs#swiftPackages.Dispatch^out' | grep -v -- '-dev\|-man')
DD=$(resolve 'nixpkgs#swiftPackages.Dispatch^dev' | grep -- -dev)

export LD_LIBRARY_PATH="$F/lib/swift/linux:$D/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

# swift runはビルドオプションを実行ファイル名より前に置く必要がある
exec nix "${NIXFLAGS[@]}" shell nixpkgs#swift nixpkgs#swiftpm -c \
    swift run \
    -Xswiftc -I"$F/lib/swift/linux/x86_64" \
    -Xswiftc -I"$D/lib/swift" \
    -Xswiftc -I"$DD/include" \
    -Xswiftc -I"$FD/include" \
    -Xcc -I"$DD/include" \
    -Xcc -I"$FD/include" \
    -Xlinker -L"$F/lib/swift/linux" \
    -Xlinker -L"$D/lib" \
    kioku-conformance Tests/KiokuKitTests/Resources/crdt_vectors.json
