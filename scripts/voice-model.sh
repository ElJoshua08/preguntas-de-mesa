#!/usr/bin/env bash
# Downloads the voice that the app carries inside (129 MB). It is not in the repository.
set -euo pipefail
cd "$(dirname "$0")/../app/src-tauri"
name=sherpa-onnx-supertonic-3-tts-int8-2026-05-11
if [ -f voice-model/voice.bin ]; then exit 0; fi
rm -rf voice-model.part
mkdir voice-model.part
curl -fL --retry 3 "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/$name.tar.bz2" |
  tar xj -C voice-model.part --strip-components=1
(cd voice-model.part && sha256sum -c --quiet ../voice-model.sha256)
mv voice-model.part voice-model
