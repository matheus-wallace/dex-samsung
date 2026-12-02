#!/usr/bin/env bash
# Build the Android backend from scrcpy 5.0.1 plus upstream PR #7055.
set -euo pipefail
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_dir"
printf '%s\n' \
  'a24b996ac23d0f674d3237c00b39a97829d8acbe9e1657a6c216fd51ea488ee5  tools/scrcpy-v5.0.1-source.tar.gz' \
  '5f04b0e03d4ddc70bfde4b56f2b009203ee02778cb78ca38606c6a9dd58c85c7  tools/scrcpy-pr7055.patch' \
  | sha256sum --check
build_stage=$(mktemp -d "$repo_dir/tools/scrcpy-source-build.XXXXXX")
trap 'rm -rf -- "$build_stage"' EXIT
tar -xzf tools/scrcpy-v5.0.1-source.tar.gz -C "$build_stage"
patch --fuzz=0 -p1 -d "$build_stage/scrcpy-5.0.1" < tools/scrcpy-pr7055.patch
patch --fuzz=0 -p1 -d "$build_stage/scrcpy-5.0.1" < backend/controller-recents-recovery.patch
patch --fuzz=0 -p1 -d "$build_stage/scrcpy-5.0.1" < backend/desktop-wallpaper.patch
patch --fuzz=0 -p1 -d "$build_stage/scrcpy-5.0.1" < backend/desktop-startup-keyframe.patch
cp backend/RecentsRecovery.java "$build_stage/scrcpy-5.0.1/server/src/main/java/com/genymobile/scrcpy/control/"
cp backend/DesktopWallpaper.java "$build_stage/scrcpy-5.0.1/server/src/main/java/com/genymobile/scrcpy/video/"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_PLATFORM="${ANDROID_PLATFORM:-37.0}"
export ANDROID_BUILD_TOOLS="${ANDROID_BUILD_TOOLS:-36.0.0}"
export BUILD_DIR="$repo_dir/tools/scrcpy-android17-build"
export JAVA_HOME="${JAVA_HOME:-$HOME/.sdkman/candidates/java/current}"
export PATH="$JAVA_HOME/bin:$PATH"
bash "$build_stage/scrcpy-5.0.1/server/build_without_gradle.sh"
