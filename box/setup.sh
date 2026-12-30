#!/bin/sh
set -eu
cd /opt/artex
[ -f docker-compose.yml ]
[ ! -e skills/edr-bypass-re ]
chmod go-w .
find . -path ./data -prune -o -path ./keys -prune -o ! -type l -perm /022 -exec chmod go-w {} +
if [ ! -f .env ]; then
  umask 077
  rand() { head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n'; }
  cat > .env <<EOF
ARTEX_BIND_ADDR=0.0.0.0
POSTGRES_USER=artex
POSTGRES_DB=artex
POSTGRES_PASSWORD=$(rand)
ARTEX_RUNNER_TOKEN=$(rand)
ARTEX_SANDBOX=required
ARTEX_UNTRUSTED_BOUNDARY=1
ARTEX_VERSION=v0.7.2
ARTEX_LLM_PRIVATE_ENDPOINTS=
COMPOSE_PROJECT_NAME=artex
EOF
fi
cp /box/docker-compose.override.yml .
mkdir -p data/tasks data/egress-audit keys
sed 's/=.*/=(set)/' .env
