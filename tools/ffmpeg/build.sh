#!/usr/bin/env bash
# Builds the FFmpeg that is shipped inside a sold product: no GPL parts,
# no "nonfree" parts, Apple's own encoders for H.264/HEVC/ProRes/AAC, and
# only the formats a first release needs.
#
# It downloads the FFmpeg source (about 11 MB) from ffmpeg.org and refuses
# to build unless the archive matches the pinned checksum below. The checksum
# was compared with the one Homebrew records for the same release; the
# release signature was not checked (no gpg on the baseline machine).
set -euo pipefail

# Oldest macOS the binaries will start on. A placeholder until the product's
# minimum system is decided; without it the build targets only the build machine's macOS.
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
VERSION="8.0.1"
SHA256="05ee0b03119b45c0bdb4df654b96802e909e0a752f72e4fe3794f487229e5a41"
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$HERE/work"
OUT="$HERE/out"
mkdir -p "$WORK" "$OUT"
cd "$WORK"

if [ ! -f "ffmpeg-$VERSION.tar.xz" ]; then
    curl --fail --location --output "ffmpeg-$VERSION.tar.xz" "https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz"
fi
echo "$SHA256  ffmpeg-$VERSION.tar.xz" | shasum -a 256 --check --quiet
if [ ! -d "ffmpeg-$VERSION" ]; then
    tar -xf "ffmpeg-$VERSION.tar.xz"
fi
cd "ffmpeg-$VERSION"

./configure \
    --prefix="$OUT" \
    --arch=arm64 \
    --disable-debug --disable-doc --disable-ffplay \
    --disable-network --disable-autodetect \
    --enable-zlib \
    --disable-everything \
    --enable-videotoolbox --enable-audiotoolbox \
    --enable-decoder=h264,hevc,prores,aac,mp3,pcm_s16le,pcm_s24le,pcm_f32le,png,mjpeg,webp,rawvideo,wrapped_avframe \
    --enable-encoder=h264_videotoolbox,hevc_videotoolbox,prores_videotoolbox,aac_at,pcm_s16le,pcm_f32le,png,mjpeg,rawvideo,wrapped_avframe \
    --enable-demuxer=mov,wav,mp3,aac,image2,rawvideo,pcm_s16le,pcm_f32le,image_png_pipe,image_jpeg_pipe,image_webp_pipe,concat \
    --enable-muxer=mp4,mov,wav,image2,rawvideo,null,pcm_f32le \
    --enable-parser=h264,hevc,aac,mpegaudio,png,mjpeg,webp \
    --enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,aac_adtstoasc \
    --enable-protocol=file,pipe \
    --enable-filter=scale,format,fps,null,anull,aresample,aformat,loudnorm,volume,amix,testsrc2,sine \
    --enable-indev=lavfi \
    --enable-swscale --enable-swresample

make -j"$(sysctl -n hw.ncpu)"
make install

FFMPEG="$OUT/bin/ffmpeg"
"$FFMPEG" -hide_banner -L | head -4
"$FFMPEG" -hide_banner -buildconf | grep -E "gpl|nonfree" && { echo "GPL or nonfree parts present: do not ship" >&2; exit 1; } || echo "no GPL or nonfree flags"

# configure drops a part silently when something it needs is missing (the
# first run lost PNG because zlib was off), so check each part by name.
missing=0
require() { # kind, names...
    local kind="$1"; shift
    # Some readers go by several names ("mov,mp4,m4a"); any one of them counts.
    local have; have="$("$FFMPEG" -hide_banner "-$kind" | awk '{print $2}' | tr ',' '\n')"
    for name in "$@"; do
        grep -qx "$name" <<<"$have" || { echo "missing $kind: $name" >&2; missing=1; }
    done
}
# wrapped_avframe carries frames from built-in test sources and into the "null" output.
require encoders wrapped_avframe h264_videotoolbox hevc_videotoolbox prores_videotoolbox aac_at pcm_s16le pcm_f32le png mjpeg rawvideo
require decoders wrapped_avframe h264 hevc prores aac mp3 pcm_s16le pcm_s24le pcm_f32le png mjpeg webp rawvideo
# Raw 32-bit float sound is how the mixer and the helper exchange audio.
require muxers mp4 mov wav image2 f32le
# The *_pipe readers recognise a picture by its contents, so stored files need no extension.
require demuxers mov wav mp3 aac f32le png_pipe jpeg_pipe webp_pipe
# Joins a video's scenes, each encoded on its own, without encoding them again.
require demuxers concat
require filters scale format fps aresample aformat loudnorm volume amix
[ "$missing" -eq 0 ] || exit 1
echo "all required parts present"

# Nothing outside macOS itself may be linked in.
if otool -L "$FFMPEG" "$OUT/bin/ffprobe" | grep -vE '/usr/lib/|/System/Library/|:$'; then
    echo "links against something outside macOS" >&2; exit 1
fi
otool -l "$FFMPEG" | grep -A3 LC_BUILD_VERSION | grep minos
ls -la "$FFMPEG" "$OUT/bin/ffprobe"
