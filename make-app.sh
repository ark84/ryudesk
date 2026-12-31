#!/bin/zsh
set -e
cd "$(dirname "$0")"
cargo build --release
APP="$HOME/Desktop/RyuDesk.app"
pkill -x ryudesk 2>/dev/null || true
sleep 1
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/ryudesk "$APP/Contents/MacOS/ryudesk"
gunzip -c data/ryudesk.db.gz > "$APP/Contents/Resources/ryudesk.db"
mkdir -p "$APP/Contents/Resources/tools"
cp tools/transcribe.sh tools/setup-whisper.sh "$APP/Contents/Resources/tools/"
cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>RyuDesk</string>
  <key>CFBundleExecutable</key><string>ryudesk</string>
  <key>CFBundleIdentifier</key><string>local.ryu.ryudesk</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSScreenCaptureUsageDescription</key>
  <string>RyuDesk captures a region you drag to OCR Japanese text.</string>
</dict>
</plist>
PLIST
# Stable self-signed identity: ad-hoc signing
# changes the code hash every rebuild, resetting TCC grants (Screen
# Recording here). Persistent cert in a dedicated keychain keeps the grant.
SIGN_NAME="RyuDesk Dev Signing"
SIGN_KC="$HOME/Library/Keychains/ryudesk-signing.keychain-db"
if ! security find-identity -v -p codesigning "$SIGN_KC" 2>/dev/null | grep -q "$SIGN_NAME"; then
  TMPD=$(mktemp -d)
  cat > "$TMPD/cert.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $SIGN_NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CNF
  openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
    -keyout "$TMPD/key.pem" -out "$TMPD/cert.pem" -config "$TMPD/cert.cnf" 2>/dev/null
  security create-keychain -p ryudesk "$SIGN_KC" 2>/dev/null || true
  security unlock-keychain -p ryudesk "$SIGN_KC"
  security set-keychain-settings "$SIGN_KC"
  security import "$TMPD/key.pem" -k "$SIGN_KC" -T /usr/bin/codesign
  security import "$TMPD/cert.pem" -k "$SIGN_KC" -T /usr/bin/codesign
  security add-trusted-cert -r trustRoot -p codeSign -k "$SIGN_KC" "$TMPD/cert.pem" 2>/dev/null || true
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k ryudesk "$SIGN_KC" >/dev/null
  rm -rf "$TMPD"
fi
security unlock-keychain -p ryudesk "$SIGN_KC" 2>/dev/null || true
TMPD=$(mktemp -d)
if security find-certificate -c "$SIGN_NAME" -p "$SIGN_KC" > "$TMPD/cert.pem" 2>/dev/null; then
  security add-trusted-cert -r trustRoot -p codeSign -k "$SIGN_KC" "$TMPD/cert.pem" 2>/dev/null || true
fi
rm -rf "$TMPD"
SIGN_ID=$(security find-identity -v -p codesigning "$SIGN_KC" | awk '/RyuDesk Dev Signing/ {print $2; exit}')
sign_app() {
  for attempt in 1 2 3 4 5 6; do
    xattr -cr "$APP" 2>/dev/null || true
    find "$APP" -name '._*' -delete 2>/dev/null || true
    if codesign --force --sign "$1" --keychain "$SIGN_KC" "$APP"; then
      return 0
    fi
    sleep 2
  done
  return 1
}
if [ -n "$SIGN_ID" ] && sign_app "$SIGN_ID"; then
  echo "Signed with stable identity: $SIGN_NAME"
else
  echo "Stable signing failed, falling back to ad-hoc (Screen Recording grant will reset)"
  sign_app -
fi
echo "Built $APP"
open "$APP"
