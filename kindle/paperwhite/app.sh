#!/bin/sh
# Starts the dashboard app full screen. Started by emergency.sh at boot and by hadash.sh when the Kindle wakes.
# - Pauses the Kindle UI (framework + lab126_gui), otherwise it keeps drawing over the app.
# - /mnt/us/hadash/restart (dropped from the computer by install.sh): the app exits and this script restarts it.
# - Power button: the app writes /tmp/kindle-ha-sleep and exits; we give the Kindle back its UI and real sleep
#   (hadash.sh shows the sleep image; waking up restarts the app).
# - Long press (3 s): the app exits for good until next reboot (/tmp/kindle-ha-pause) and the Kindle UI comes back.
#   Starting this script again (documents/hadash-start.sh) brings the app back.
PATH=$PATH:/usr/sbin:/sbin   # stop and start are in /sbin, which an SSH session does not have on its PATH
D=/mnt/us/hadash
LOG=$D/hadash.log
PIDF=/tmp/hadash-app.pid

[ -f $PIDF ] && kill -0 "$(cat $PIDF)" 2>/dev/null && exit 0
echo $$ > $PIDF
# Started on purpose (boot, library, wake-up), so a pause left by a 3 s press no longer applies: otherwise
# the next power-button sleep would never bring the app back
rm -f /tmp/kindle-ha-asleep /tmp/kindle-ha-sleep /tmp/kindle-ha-pause
log() { echo "$(date '+%F %T') app: $*" >> $LOG; }

ui_pause()  { log "pause Kindle UI: $(stop framework 2>&1 | tr '\n' ' ') $(stop lab126_gui 2>&1 | tr '\n' ' ')"; }
ui_resume() { log "resume Kindle UI: $(start lab126_gui 2>&1 | tr '\n' ' ') $(start framework 2>&1 | tr '\n' ' ')"; }

# hadash.sh updated from the computer: restart it so the new version runs
if [ "$(md5sum $D/hadash.sh | cut -d" " -f1)" != "$(cat /tmp/hadash.version 2>/dev/null)" ]; then
  log "restarting hadash.sh (new version)"
  [ -f /tmp/hadash.pid ] && kill "$(cat /tmp/hadash.pid)" 2>/dev/null
  killall lipc-wait-event 2>/dev/null
  rm -f /tmp/hadash.pid
  ( sh $D/hadash.sh ) > /dev/null 2>&1 &
fi

ui_pause
lipc-set-prop com.lab126.powerd preventScreenSaver 1
log "start"
APP_DIR=$D $D/home >> $LOG 2>&1
rm -f $PIDF

if [ -f $D/restart ]; then rm -f $D/restart; exec sh $D/app.sh; fi

if [ -f /tmp/kindle-ha-sleep ]; then
  # Power button: hand the Kindle back its UI, wait until it is ready, then trigger its real sleep
  rm -f /tmp/kindle-ha-sleep
  lipc-set-prop com.lab126.powerd preventScreenSaver 0
  ui_resume
  i=0
  until [ -n "$(lipc-get-prop com.lab126.appmgrd activeApp 2>/dev/null)" ] || [ $i -ge 60 ]; do sleep 1; i=$((i + 1)); done
  sleep 3
  log "Kindle going to sleep (UI ready after ${i} s)"
  lipc-set-prop com.lab126.powerd powerButton 1
  exit 0
fi

[ -f /tmp/kindle-ha-asleep ] && exit 0   # the Kindle went to sleep on its own: the UI stays paused
log "exit"
lipc-set-prop com.lab126.powerd preventScreenSaver 0
ui_resume
