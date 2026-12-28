#!/bin/sh
set -u
list=/box/images.txt
total=$(grep -c '@sha256:' "$list" 2>/dev/null) || exit 1
n=0
while read -r name ref; do
  case "$ref" in *@sha256:*) ;; *) continue ;; esac
  n=$((n + 1))
  [ "$(docker image inspect -f '{{.Id}}' "$name" 2>/dev/null)" != "${ref#*@}" ] || continue
  echo "#0 [downloading part $n of $total]"
  try=1
  until docker pull "$ref"; do
    [ "$try" -lt 4 ] || exit 1
    try=$((try + 1))
    echo "#0 [connection problem, trying again]"
    sleep 5
  done
  docker tag "$ref" "$name" || exit 1
done < "$list"
