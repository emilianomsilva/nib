#!/bin/sh
set -e

# Runs as root: fix ownership of the (possibly fresh) named volume, then drop
# privileges to the toth user and start the API.
chown toth:toth /data

exec runuser -u toth -- /usr/local/bin/toth-api "$@"
