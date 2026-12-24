#!/bin/sh
# Name: Home dashboard - start
# Shows up in the Kindle library (jailbreak "scriptlets"): tap to (re)start the dashboard.
rm -f /mnt/us/hadash/disabled /tmp/kindle-ha-pause
# Detached from the caller: app.sh stops the Kindle UI, and the library runs inside it
S=; [ -x /usr/bin/setsid ] && S=setsid
( $S sh /mnt/us/hadash/hadash.sh ) > /dev/null 2>&1 &
( sleep 2; $S sh /mnt/us/hadash/app.sh ) > /dev/null 2>&1 &
