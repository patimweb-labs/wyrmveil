#!/usr/bin/env bash
# Spielt die Linux-Pakete in frischen Containern ein, startet die App ohne
# Bildschirm und entfernt sie wieder. Aufruf: probe.sh Ordner
set -euo pipefail
dir=$(cd "$1" && pwd)
run=$(command -v docker || command -v podman)
# Ohne Bildschirm endet die App mit einer Meldung, aber sie muss laden.
check='desktop=/usr/share/applications/wyrmveil.desktop
test -x /usr/bin/wyrmveil && grep -q "^Exec=wyrmveil$" $desktop
! ldd /usr/bin/wyrmveil* | grep "not found"
out=$(wyrmveil 2>&1 || true); ! echo "$out" | grep -E "error while loading|GLIBC"'
"$run" run --rm -v "$dir:/p:ro,z" docker.io/library/ubuntu:24.04 bash -ec "
    apt-get -qq update; apt-get -qq install -y --no-install-recommends /p/Wyrmveil-Linux.deb > /dev/null
    $check
    apt-get -qq remove -y wyrmveil > /dev/null; test ! -e /usr/bin/wyrmveil; echo DEB ok"
"$run" run --rm -v "$dir:/p:ro,z" docker.io/library/fedora:latest bash -ec "
    dnf -q install -y /p/Wyrmveil-Linux.rpm > /dev/null
    $check
    dnf -q remove -y wyrmveil > /dev/null; test ! -e /usr/bin/wyrmveil; echo RPM ok"
