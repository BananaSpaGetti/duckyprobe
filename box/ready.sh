#!/bin/sh
want=$(awk '/duckyprobe-src.zip/{print $1}' /src/SHA256SUMS)
[ -n "$want" ] && [ "$(cat /opt/artex/.installed 2>/dev/null)" = "$want" ]
