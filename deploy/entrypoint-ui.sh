#!/bin/sh
set -eu

dns_server="${TOTH_DNS_SERVER:-$(awk '$1 == "nameserver" { print $2; exit }' /etc/resolv.conf)}"
if [ -z "${dns_server}" ]; then
    echo "UI proxy DNS resolver is not configured" >&2
    exit 1
fi

case "${dns_server}" in
    *[!0-9A-Fa-f:.]*)
        echo "UI proxy DNS resolver is invalid" >&2
        exit 1
        ;;
esac

max_request_bytes="${TOTH_MAX_REQUEST_BYTES:-268435456}"
case "${max_request_bytes}" in
    ''|*[!0-9]*)
        echo "TOTH_MAX_REQUEST_BYTES must be a positive integer" >&2
        exit 1
        ;;
esac
if [ "${max_request_bytes}" -le 0 ]; then
    echo "TOTH_MAX_REQUEST_BYTES must be positive" >&2
    exit 1
fi
if [ "${max_request_bytes}" -gt 268435456 ]; then
    echo "TOTH_MAX_REQUEST_BYTES cannot exceed 268435456" >&2
    exit 1
fi
max_body_bytes=$((max_request_bytes + 1048576))

sed -e "s/__TOTH_DNS_SERVER__/${dns_server}/g" \
    -e "s/__TOTH_MAX_BODY_BYTES__/${max_body_bytes}/g" \
    /etc/nginx/nginx-ui.conf.template > /etc/nginx/conf.d/default.conf

exec nginx -g 'daemon off;'
