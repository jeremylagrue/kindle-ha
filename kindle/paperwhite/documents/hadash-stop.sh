#!/bin/sh
# Name: Home dashboard - stop
# Stops the dashboard and keeps it off at the next boot (until "start").
PATH=$PATH:/usr/sbin:/sbin   # start is in /sbin, which an SSH session does not have on its PATH
touch /mnt/us/hadash/disabled
[ -f /tmp/hadash-app.pid ] && kill "$(cat /tmp/hadash-app.pid)" 2>/dev/null
[ -f /tmp/hadash.pid ] && kill "$(cat /tmp/hadash.pid)" 2>/dev/null
killall home lipc-wait-event 2>/dev/null
rm -f /tmp/hadash.pid /tmp/hadash-app.pid
lipc-set-prop com.lab126.powerd preventScreenSaver 0
start lab126_gui 2>/dev/null; start framework 2>/dev/null
