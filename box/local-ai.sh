#!/bin/sh
# local-ai.sh PORT: the program may reach an AI on this port of the PC
# local-ai.sh off:  it may reach no port of the PC
# local-ai.sh rule: set the firewall again from the saved port
set -eu
cd /opt/artex
key=ARTEX_LLM_PRIVATE_ENDPOINTS
if [ "$1" != rule ]; then
  want=
  [ "$1" = off ] || want="host.docker.internal:$1"
  if [ "$(sed -n "s/^$key=//p" .env)" != "$want" ]; then
    umask 077
    { grep -v "^$key=" .env; echo "$key=$want"; } > .env.new
    mv .env.new .env
  fi
fi
port=$(sed -n "s/^$key=host.docker.internal://p" .env 2>/dev/null || true)
iptables -F LOCAL-AI
if [ -n "$port" ]; then
  host=$(getent ahostsv4 host.docker.internal | awk 'NR==1{print $1}')
  iptables -A LOCAL-AI -o eth0 -d "$host" -p tcp --dport "$port" -j ACCEPT
fi
[ "$1" = rule ] || docker compose up -d --no-build
