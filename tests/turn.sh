#!/usr/bin/env bash
# Zwingt Verbindungen über einen TURN-Server, der nur für diesen Test läuft.
set -euo pipefail
cd "$(dirname "$0")/.."
engine=$(command -v podman || command -v docker)
pass=$(head -c 16 /dev/urandom | od -An -tx1 | tr -d ' \n')
name=wyrmveil-turn-probe-$$
"$engine" run -d --rm --name $name -p 127.0.0.1:34780:3478/udp docker.io/coturn/coturn \
    -n --log-file=stdout --lt-cred-mech --realm=probe --user=probe:"$pass" --no-tls --no-cli >/dev/null
trap '"$engine" stop -t 2 $name >/dev/null' EXIT
sleep 1
WYRMVEIL_TURN="turn:127.0.0.1:34780?transport=udp probe $pass" \
    cargo test --locked -p wyrmveil-rtc --test verbindung relay -- --ignored --nocapture
