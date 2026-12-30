#!/bin/sh
set -eu
HOST_V4=$(getent ahostsv4 host.docker.internal | awk 'NR==1{print $1}')
[ -n "$HOST_V4" ]
iptables -N DOCKER-USER 2>/dev/null || iptables -F DOCKER-USER
iptables -A DOCKER-USER -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
iptables -N LOCAL-AI 2>/dev/null || iptables -F LOCAL-AI
iptables -A DOCKER-USER -j LOCAL-AI
sh /box/local-ai.sh rule
iptables -A DOCKER-USER -o eth0 -d "$SHOP_V4" -p tcp --dport 8080 -j RETURN
for net in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 100.64.0.0/10; do
  iptables -A DOCKER-USER -o eth0 -d "$net" -j DROP
done
if [ "${INTERNET:-off}" = on ]; then
  iptables -A DOCKER-USER -o eth0 -j RETURN
  DNS=""
else
  iptables -A DOCKER-USER -o eth0 -j REJECT
  DNS="--dns=192.0.2.1"
fi
iptables -A DOCKER-USER -j RETURN
ip6tables -P FORWARD DROP
env=/opt/artex/.env
if grep -qx 'OPENAI_API_KEY=local' "$env" 2>/dev/null; then
  sed -i -e '/^ARTEX_LLM_PROVIDER=/d' -e '/^ARTEX_LLM_BASE_URL=/d' -e '/^ARTEX_LLM_MODEL=/d' -e '/^OPENAI_API_KEY=/d' "$env"
fi
exec dockerd-entrypoint.sh dockerd --host=unix:///var/run/docker.sock --iptables=true --host-gateway-ip="$HOST_V4" $DNS
