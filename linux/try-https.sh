#!/bin/sh
# Tries the HTTPS of cloud models on Linux against two servers on this computer: one with a certificate that is trusted
# for this test only, and one without. Nothing is changed on the system.
#
#   sh linux/try-https.sh [more flags for cargo test]
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'kill "$server" 2>/dev/null; rm -r "$work"' EXIT
for name in good wrong; do
    openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=AnviLLM test, $name" \
        -keyout "$work/$name-root.key" -out "$work/$name-root.pem" 2>/dev/null
    openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost" \
        -addext "basicConstraints=critical,CA:FALSE" -CA "$work/$name-root.pem" -CAkey "$work/$name-root.key" \
        -keyout "$work/$name.key" -out "$work/$name.pem" 2>/dev/null
done
python3 -I linux/try-https.py 18443 "$work/good.pem" "$work/good.key" 18444 "$work/wrong.pem" "$work/wrong.key" &
server=$!
SSL_CERT_FILE=$work/good-root.pem ANVILLM_TEST_HTTPS=https://localhost:18443/v1 ANVILLM_TEST_HTTPS_WRONG=https://localhost:18444/v1 \
    NO_PROXY=localhost,no-such-name.invalid cargo test "$@" secure::tests -- --ignored
