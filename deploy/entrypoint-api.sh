#!/bin/sh
set -e

# Runs as root: fix ownership of the (possibly fresh) named volume, then drop
# privileges to the nib user and start the API.
chown nib:nib /data

exec runuser -u nib -- /usr/local/bin/nib serve "$@"
