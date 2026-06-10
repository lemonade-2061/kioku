#!/bin/sh
# kioku-server デスクトップ移行スクリプト（rootless podman前提、sudo不要）
# 使い方: このディレクトリごとデスクトップにコピーして ./setup.sh
set -eu

cd "$(dirname "$0")"

if ! command -v podman >/dev/null; then
    echo "podman がありません。先にインストールしてください:"
    echo "  Arch:   sudo pacman -S podman"
    echo "  Debian: sudo apt install podman"
    exit 1
fi

echo "[1/4] コンテナイメージをロード"
podman load -i kioku-server-image.tar

echo "[2/4] データベースを配置"
mkdir -p "$HOME/.local/share/kioku-server"
if [ -f "$HOME/.local/share/kioku-server/kioku.db" ]; then
    echo "  既存のkioku.dbがあるため上書きしません（移行データは kioku.db.new として保存）"
    cp kioku.db "$HOME/.local/share/kioku-server/kioku.db.new"
else
    cp kioku.db "$HOME/.local/share/kioku-server/"
fi

echo "[3/4] Quadletユニットを設置"
mkdir -p "$HOME/.config/containers/systemd"
cp kioku.container "$HOME/.config/containers/systemd/"
systemctl --user daemon-reload

echo "[4/4] 起動 + ブート時自動起動を有効化"
systemctl --user start kioku.service
# lingerでログインしていなくてもユーザーサービスが動くようにする
loginctl enable-linger "$(whoami)"

sleep 2
if curl -sf http://127.0.0.1:8765/api/health >/dev/null; then
    echo
    echo "OK: kioku-server が http://0.0.0.0:8765 で稼働中"
    echo "状態確認:   systemctl --user status kioku"
    echo "ログ:       journalctl --user -u kioku -f"
else
    echo "起動確認に失敗。journalctl --user -u kioku を見てください"
    exit 1
fi
