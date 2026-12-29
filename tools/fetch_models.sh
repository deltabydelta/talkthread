#!/bin/bash
# Gets the three open models into third_party and refuses any file whose checksum differs. 1.9 GB, once.
# Whisper large v3 turbo (MIT) writes down speech, Silero (MIT) finds silence, Qwen 3.5 2B (Apache 2.0) runs the styles.
set -euo pipefail
cd "$(dirname "$0")/.."
get() { # file, address, checksum
  local file="third_party/$1"
  mkdir -p "$(dirname "$file")"
  if [ ! -f "$file" ] || [ "$(shasum -a 256 "$file" | cut -d' ' -f1)" != "$3" ]; then
    curl -fsSL "$2" -o "$file.part"
    [ "$(shasum -a 256 "$file.part" | cut -d' ' -f1)" = "$3" ] || { echo "Checksum of $1 differs" >&2; exit 1; }
    mv "$file.part" "$file"
  fi
  echo "$file is there"
}
get whisper/whisper.bin https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin \
  394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2
get whisper/silence.bin https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin \
  2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987
get styles/Qwen3.5-2B-Q4_K_M.gguf https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf \
  aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223
