#!/usr/bin/env bash
# Fetches the fonts the compositor draws captions with. All are under the
# SIL Open Font License 1.1, which allows bundling them in a sold product.
# Files come from the Google Fonts repository at a pinned commit and must
# match the pinned SHA-256; anything else is refused.
set -euo pipefail

COMMIT="c30b221beb0c1da59d563feb91ec8656a1fa972a"
BASE="https://raw.githubusercontent.com/google/fonts/$COMMIT/ofl"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/../../assets/fonts"

fetch() { # url, destination, sha256
    local tmp; tmp="$(mktemp)"
    curl --fail --location --silent --show-error --output "$tmp" "$1"
    echo "$3  $tmp" | shasum -a 256 --check --quiet || { rm -f "$tmp"; echo "checksum mismatch: $1" >&2; exit 1; }
    mkdir -p "$(dirname "$2")"
    mv "$tmp" "$2"
}

fetch "$BASE/inter/Inter%5Bopsz%2Cwght%5D.ttf" "$OUT/Inter/Inter.ttf" \
    29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031
fetch "$BASE/inter/OFL.txt" "$OUT/Inter/OFL.txt" \
    5b9321a4298cfeb6b34354164a1c3afc3db114569984c502b9b35d988fd58c57
fetch "$BASE/notosansdevanagari/NotoSansDevanagari%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansDevanagari/NotoSansDevanagari.ttf" \
    14ec4af41f27482216d1c2229f417ff9b1425e1babb014e57d1d40d03229853e
fetch "$BASE/notosansdevanagari/OFL.txt" "$OUT/NotoSansDevanagari/OFL.txt" \
    a216f6f8d85c7228093e0ee5e258d9d377e6671f68acb4db1930b29583d0f331
fetch "$BASE/notosansbengali/NotoSansBengali%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansBengali/NotoSansBengali.ttf" \
    dcd42978094e584a849c84a51450eeac40c8826057d566ea6d4b9627a403a05a
fetch "$BASE/notosansbengali/OFL.txt" "$OUT/NotoSansBengali/OFL.txt" \
    754f0e221aa7d5a915489f3bf1f20fe53ddc35ab2834a4d91656d78f9622de70
fetch "$BASE/notosanstamil/NotoSansTamil%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansTamil/NotoSansTamil.ttf" \
    aa3a9b321f4b0bb2c40203ffbde9af89713227866e0e13f76e5b9eeea727cf88
fetch "$BASE/notosanstamil/OFL.txt" "$OUT/NotoSansTamil/OFL.txt" \
    f8ff8ce7d0a81bf8d5e121c635ef027250c531f2fd37d5988b8dd6e45f19d7f1
fetch "$BASE/notosanstelugu/NotoSansTelugu%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansTelugu/NotoSansTelugu.ttf" \
    e618af7bf999df192ed4f388eba2e563f2b5015034e9cbb317b5bd793bd7334d
fetch "$BASE/notosanstelugu/OFL.txt" "$OUT/NotoSansTelugu/OFL.txt" \
    481c72a8f1b4f645a7e6b10326be41b2da2c15cb470ff48a07fab773eed00102
fetch "$BASE/notosansgujarati/NotoSansGujarati%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansGujarati/NotoSansGujarati.ttf" \
    9901d8552f1dd5d2c50dbd4caa6f6e174e74e8264f06594ab259ae6e7b1ac428
fetch "$BASE/notosansgujarati/OFL.txt" "$OUT/NotoSansGujarati/OFL.txt" \
    c0b88977aa18b5e4fd05d646d560da89fde61b6581fa4507cb00dd90bd1bf7d4
fetch "$BASE/notosanskannada/NotoSansKannada%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansKannada/NotoSansKannada.ttf" \
    cca4f3b3a8cb12fb261f1b43baf5d2f7f59d90fe123d41f0065ed3a183997ec9
fetch "$BASE/notosanskannada/OFL.txt" "$OUT/NotoSansKannada/OFL.txt" \
    9d49a4e56df9b36403b139f48bf07fd87cc5e716cb3203c54b04b674adb16238
fetch "$BASE/notosansmalayalam/NotoSansMalayalam%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansMalayalam/NotoSansMalayalam.ttf" \
    312e0e7c3cc15fa09eb42a8f749eeb246b593ed420e3c81aafe8d910c3a6fb56
fetch "$BASE/notosansmalayalam/OFL.txt" "$OUT/NotoSansMalayalam/OFL.txt" \
    1df18163a0bf60f02131401ba1609df90051f40c4047684dda1c8a2e9586f7f2
fetch "$BASE/notosansgurmukhi/NotoSansGurmukhi%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansGurmukhi/NotoSansGurmukhi.ttf" \
    1e6f728fa620e566f842d81e220265813faa12771214765d289c98e035adc5f2
fetch "$BASE/notosansgurmukhi/OFL.txt" "$OUT/NotoSansGurmukhi/OFL.txt" \
    3f7451b7e2c8381be0c5712f7b0dd5c2d75fe787ae16a99f18b7fa45627a0fde
fetch "$BASE/notosansoriya/NotoSansOriya%5Bwdth%2Cwght%5D.ttf" "$OUT/NotoSansOriya/NotoSansOriya.ttf" \
    910342275d619081b896b4ed25fd9ad6ff320c25591b810de1fcc4beb153ba82
fetch "$BASE/notosansoriya/OFL.txt" "$OUT/NotoSansOriya/OFL.txt" \
    c90ff15ade263a49148e35af34e9c177c6d56881e81260b29f10123e9e227eca
echo "fonts ready in $OUT"
