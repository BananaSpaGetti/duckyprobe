#!/bin/sh
set -eu
cd /opt/artex
exec 9>.install.lock
flock -n 9 || { echo "#0 [already installing in the background, waiting]"; flock 9; }
want=$(awk '/duckyprobe-src.zip/{print $1}' /src/SHA256SUMS)
[ -n "$want" ] || { echo "SHA256SUMS does not name the source"; exit 1; }
[ "$(cat .installed 2>/dev/null)" != "$want" ] || exit 0

if [ -f .installed ]; then
  echo "#0 [saving your data before the update]"
  docker compose up -d --no-build --wait postgres
  mkdir -p backup
  chmod 700 backup
  dump="backup/$(date +%Y%m%d-%H%M%S).dump"
  docker compose exec -T postgres sh -c 'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc' > "$dump.part"
  docker compose exec -T postgres pg_restore -l < "$dump.part" > /dev/null
  mv "$dump.part" "$dump"
fi

if [ "$(cat .unpacked 2>/dev/null)" != "$want" ]; then
  have=$(sha256sum /src/duckyprobe-src.zip | awk '{print $1}')
  [ "$want" = "$have" ] || { echo "source zip does not match SHA256SUMS"; exit 1; }
  rm -rf .unpack
  mkdir .unpack
  unzip -q /src/duckyprobe-src.zip -d .unpack
  (cd .unpack/duckyprobe && find . ! -type d | sort) > .files.new
  if [ -f .files ]; then
    grep -vxFf .files.new .files | while read -r gone; do rm -f "$gone"; done
  fi
  tar -C .unpack/duckyprobe -cf - . | tar -xf - -C .
  mv .files.new .files
  rm -rf .unpack
  echo "$want" > .unpacked
fi

sh /box/setup.sh
if ! sh /box/pull.sh; then
  wget -q -T 15 -O /dev/null 'https://auth.docker.io/token?service=registry.docker.io' || { echo "#0 [connection problem, the download stopped, start again to go on]"; exit 1; }
  echo "#0 [no ready-made program to download, building it from source: 15-40 minutes]"
  docker compose --progress plain --profile build-only build
fi
docker compose up -d --no-build
echo "$want" > .installed
sh /box/tidy.sh
