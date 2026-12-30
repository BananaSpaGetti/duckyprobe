#!/bin/sh
docker images --digests --format '{{.Repository}}@{{.Digest}}' | grep '^ghcr.io/bananaspagetti/' | while read -r ref; do
  grep -qF "$ref" /box/images.txt || docker image rm "$ref" > /dev/null 2>&1
done
exit 0
