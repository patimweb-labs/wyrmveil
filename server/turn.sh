#!/bin/sh
# Ein einziger offener Port genügt: Beide Seiten melden sich hier an, und der
# Dienst reicht die verschlüsselten Pakete intern von der einen zur anderen.
# Weiterleiten kann er nur zu sich selbst, nicht ins Heimnetz oder Internet.
set -eu
case "$TURN_SECRET" in ''|*[!a-f0-9]*) echo "Geheimnis fehlt"; exit 1 ;; esac
[ "${#TURN_SECRET}" -eq 64 ] || exit 1
ip=$(hostname -i | cut -d' ' -f1)
umask 077
cat >/tmp/turn.conf <<CONF
realm=wyrmveil
use-auth-secret
static-auth-secret=$TURN_SECRET
listening-ip=$ip
relay-ip=$ip
listening-port=3478
min-port=49200
max-port=49263
relay-threads=2
total-quota=48
user-quota=8
no-tls
no-tcp
no-tcp-relay
no-multicast-peers
no-software-attribute
log-file=stdout
pidfile=/tmp/turn.pid
userdb=/tmp/turndb
allowed-peer-ip=$ip
denied-peer-ip=0.0.0.0-255.255.255.255
denied-peer-ip=::-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff
CONF
unset TURN_SECRET
exec turnserver -c /tmp/turn.conf
