#!/usr/bin/env bash
# Downloads what Tilde needs to understand what you say aloud: an offline
# speech recogniser (sherpa-onnx) and a Spanish model for it, Kroko, into
# hearing/ next to Piper: ~/.local/share/tilde/tts, or $TILDE_TTS_DIR. It
# takes about 170 MB to download and 190 MB of disk. Only the web server
# uses it, as only a browser can record; there setup-tts.sh runs this too.
#
# Both are pinned (a version on npm, a commit on Hugging Face) and checked
# against their sha256, and put in place together, so what is there is whole.
# Without them Tilde still lets you hear yourself, and says nothing about it.
#
# Kroko's community models are Banafo's, shared under CC BY-SA. That goes for
# the .data files; the .onnx copies of them that go round are for
# non-commercial use only, so don't take the model from anywhere else.
set -euo pipefail

BASE="${TILDE_TTS_DIR:-${HOME}/.local/share/tilde/tts}"
DIR="$BASE/hearing"

# Another version also means other layouts in crates/tilde-app/src/hearing/engine.rs.
ENGINE_VERSION=2.0.4
MODEL_REV=d45212aeb212dd66083dd22710c9954f40ff8cc1
MODEL_URL="https://huggingface.co/Banafo/Kroko-ASR/resolve/$MODEL_REV/Kroko-ES-Community-64-L-Streaming-001.data"
MODEL_SHA=7b28a828ce99c8053fc6d1d44acb9ff7f2597ae878b565a2609337170ac1f240

# From npm and not from sherpa-onnx's own releases, which need bzip2.
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    ENGINE=linux-x64
    ENGINE_SHA=12ea991d3532b9f0780071e52d706ff744b3badacd54600652ea667e9a98c7ab
    LIBRARY_SHA=a90f21e18a473b0d026f8ad4ec8b01f1c4b4e78bb7f6e72aecc34b23f80de448
    RUNTIME_SHA=4b3607aebd1784b26b6f9b20e4bd974c7ab8287043e4d095cb7d2cb40b5e566e
    ;;
  Linux-aarch64)
    ENGINE=linux-arm64
    ENGINE_SHA=ac29f524c3746ad7f3ec97c5a6ee90fdae5b4bcf74c08aae558f8f89f3d26a19
    LIBRARY_SHA=4dfe6165e0eb1dfd5d42df2fe20ace890b6c695b194387a72fc7011bc03baf88
    RUNTIME_SHA=cfc800d4438f15e8d9017521326776ca7117d8783cb847ccccc2fc61ac4d540f
    ;;
  *)
    echo "No speech recogniser for $(uname -s) $(uname -m)." >&2
    exit 1
    ;;
esac

# What has to be there in the end. The model comes in one file, with these
# four in it, in this order.
FILES="$LIBRARY_SHA  libsherpa-onnx-c-api.so
$RUNTIME_SHA  libonnxruntime.so
c667079ec2bfafd51e1a76ea31e47249ad202482e760974caffca391a8fc0b6c  encoder.onnx
cc3a91fc9f2572540ac045da2e19d70351c55bbfee03d3405fb24f3477c428cc  decoder.onnx
e853cdafc3033d57676f5a4474f3af419753ed55e6eef63067746c1e6184e0e9  joiner.onnx
1be5e0a58e05d06d327df4c6b7b5e4f8aba01da6981eb016fcaceafc6a56680f  tokens.txt"
whole() { (cd "$1" 2>/dev/null && sha256sum --check --status <<<"$FILES"); }

if whole "$DIR"; then
  echo "Speech recogniser already present."
  exit
fi

mkdir -p "$BASE"
# what a killed run left; and here, as /tmp may be in memory
rm -rf "$BASE"/.hearing.*
TMP=$(mktemp -d "$BASE/.hearing.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

fetch() { # fetch URL SHA256 FILE
  curl -fsSL --retry 3 -o "$3" "$1"
  if ! sha256sum --check --status <<<"$2  $3"; then
    echo "Checksum mismatch for $1; not installing it." >&2
    exit 1
  fi
}

echo "Downloading the speech recogniser..."
mkdir "$TMP/hearing" "$TMP/package"
fetch "https://registry.npmjs.org/sherpa-onnx-$ENGINE/-/sherpa-onnx-$ENGINE-$ENGINE_VERSION.tgz" "$ENGINE_SHA" "$TMP/package.tgz"
tar -xzf "$TMP/package.tgz" -C "$TMP/package" --strip-components=1 --no-same-owner
mv "$TMP/package/"{libsherpa-onnx-c-api.so,libonnxruntime.so} "$TMP/hearing/"

echo "Downloading its Spanish model (Kroko, ~156 MB)..."
fetch "$MODEL_URL" "$MODEL_SHA" "$TMP/model.data"
# A length (32 bits) and a description, then for each file its length and the file.
at=0
part() { # part FILE: what is at $at, and on to the next
  local length
  length=$(od -An -tu4 -j "$at" -N 4 "$TMP/model.data" | tr -d ' ')
  tail -c "+$((at + 5))" "$TMP/model.data" | head -c "$length" >"$1" || true # head leaves tail with a closed pipe
  at=$((at + 4 + length))
}
part /dev/null
for file in encoder.onnx decoder.onnx joiner.onnx tokens.txt; do part "$TMP/hearing/$file"; done

chmod 755 "$TMP/hearing"
chmod 644 "$TMP/hearing"/*
if ! whole "$TMP/hearing"; then
  echo "What came out of the downloads isn't what it should be; not installing it." >&2
  exit 1
fi
rm -rf "$DIR"
mv "$TMP/hearing" "$DIR"
echo "Done. Tilde can listen to you from the next time it starts."
