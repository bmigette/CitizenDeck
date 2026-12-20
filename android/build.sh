#!/usr/bin/env bash
# Builds the Citizen Deck Android app (a full-screen window on the PC's page) without Gradle.
# Needs a JDK 17 and the Android SDK (platforms;android-35, build-tools;35.0.0).
# Output: android/build/CitizenDeck-<version>.apk, signed with a key kept in ~/.android.
set -euo pipefail
cd "$(dirname "$0")"

SDK="${ANDROID_HOME:-${LOCALAPPDATA:-$HOME}/Android/Sdk}"
JDK="${JAVA_HOME:-${LOCALAPPDATA:-$HOME}/Android/jdk-17}"
BT="$SDK/build-tools/35.0.0"
JAR="$SDK/platforms/android-35/android.jar"
EXT=""; BAT=""
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXT=".exe"; BAT=".bat" ;; esac
export JAVA_HOME="$JDK" PATH="$JDK/bin:$PATH"

VERSION=$(node -p "require('../package.json').version")
CODE=$(node -p "const [a,b,c]=require('../package.json').version.split('.').map(Number); a*10000+b*100+c")

rm -rf build && mkdir -p build/gen build/classes build/dex
"$BT/aapt2$EXT" compile --dir res -o build/res.zip
"$BT/aapt2$EXT" link -I "$JAR" --manifest AndroidManifest.xml --java build/gen \
  --min-sdk-version 24 --target-sdk-version 35 --version-code "$CODE" --version-name "$VERSION" \
  -o build/app.unaligned.apk build/res.zip
javac --release 11 -nowarn -classpath "$JAR" -d build/classes $(find src build/gen -name '*.java')
"$BT/d8$BAT" --release --min-api 24 --lib "$JAR" --output build/dex $(find build/classes -name '*.class')
(cd build/dex && "$BT/aapt$EXT" add ../app.unaligned.apk classes.dex >/dev/null)
"$BT/zipalign$EXT" -p -f 4 build/app.unaligned.apk build/app.aligned.apk

# One signing key per machine, outside the repository: updates must be signed with the same key.
KS="$HOME/.android/citizendeck.keystore"
PASS_FILE="$HOME/.android/citizendeck.keystore.pass"
mkdir -p "$HOME/.android"
if [ ! -f "$KS" ]; then
  head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n' > "$PASS_FILE"
  keytool -genkeypair -keystore "$KS" -storepass "$(cat "$PASS_FILE")" -keypass "$(cat "$PASS_FILE")" \
    -alias citizendeck -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Citizen Deck" >/dev/null
fi
OUT="build/CitizenDeck-$VERSION.apk"
"$BT/apksigner$BAT" sign --ks "$KS" --ks-pass "pass:$(cat "$PASS_FILE")" --ks-key-alias citizendeck --out "$OUT" build/app.aligned.apk
"$BT/apksigner$BAT" verify "$OUT"
echo "Built $(pwd)/$OUT"
