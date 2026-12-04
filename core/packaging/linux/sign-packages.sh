#!/usr/bin/env bash
# Detached, armored GPG signatures (<file>.asc) for the Linux packages:
#   LINUX_GPG_PRIVATE_KEY (armored secret key) [LINUX_GPG_PASSPHRASE] bash sign-packages.sh FILE...
# Users verify with: gpg --verify ride-linux-x64.tar.gz.asc ride-linux-x64.tar.gz
# (public key: docs/releases/signing.md). Without the key the files stay unsigned, unless
# IDR_SIGN=1 (CI on main and release tags), which makes a missing key an error.
set -euo pipefail
if [[ -z "${LINUX_GPG_PRIVATE_KEY:-}" ]]; then
  if [[ "${IDR_SIGN:-}" == "1" ]]; then
    echo "IDR_SIGN=1 but LINUX_GPG_PRIVATE_KEY isn't set: refusing to publish unsigned Linux packages" >&2
    exit 1
  fi
  echo "LINUX_GPG_PRIVATE_KEY not set; Linux packages are unsigned"
  exit 0
fi
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
trap 'gpgconf --kill gpg-agent >/dev/null 2>&1 || true; rm -rf "$GNUPGHOME"' EXIT
chmod 700 "$GNUPGHOME"
printf '%s\n' "$LINUX_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
for f in "$@"; do
  rm -f "$f.asc"
  gpg --batch --yes --pinentry-mode loopback --passphrase "${LINUX_GPG_PASSPHRASE:-}" \
    --armor --detach-sign --output "$f.asc" "$f"
  gpg --batch --verify "$f.asc" "$f"
  echo "signed $f"
done
