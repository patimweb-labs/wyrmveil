#!/bin/sh
set -eu
case "$TURN_IP" in ''|*[!0-9.]*) exit 1 ;; esac
case "$TURN_SECRET" in ''|*[!a-fA-F0-9]*) exit 1 ;; esac
[ "${#TURN_SECRET}" -eq 64 ] || exit 1
umask 077
cat >/tmp/turn.conf <<CONF
realm=wyrmveil
use-auth-secret
static-auth-secret=$TURN_SECRET
external-ip=$TURN_IP
listening-ip=0.0.0.0
listening-port=3478
min-port=49200
max-port=49231
relay-threads=2
total-quota=32
user-quota=4
no-tls
no-tcp
no-tcp-relay
no-multicast-peers
no-software-attribute
log-file=stdout
pidfile=/tmp/turn.pid
userdb=/tmp/turndb
denied-peer-ip=0.0.0.0-0.255.255.255
denied-peer-ip=10.0.0.0-10.255.255.255
denied-peer-ip=100.64.0.0-100.127.255.255
denied-peer-ip=127.0.0.0-127.255.255.255
denied-peer-ip=169.254.0.0-169.254.255.255
denied-peer-ip=172.16.0.0-172.31.255.255
denied-peer-ip=192.168.0.0-192.168.255.255
denied-peer-ip=::-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff
CONF
unset TURN_SECRET
exec turnserver --log-file=stdout -c /tmp/turn.conf
