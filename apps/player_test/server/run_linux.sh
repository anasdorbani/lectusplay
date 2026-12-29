#!/bin/sh
# Inside the build container: a pretend screen (Xvfb) and a pretend loudspeaker whose sound is recorded, so tones can be checked.
export XDG_RUNTIME_DIR=/tmp/run DISPLAY=:9 LIBGL_ALWAYS_SOFTWARE=1; mkdir -p -m 700 $XDG_RUNTIME_DIR; command rm -f results/linux.json
Xvfb :9 -screen 0 1280x720x24 +extension GLX >/dev/null 2>&1 &
pulseaudio -n --exit-idle-time=-1 --daemonize=yes -L "module-null-sink sink_name=test channels=2 rate=48000" -L module-native-protocol-unix 2>/dev/null
python3 -u server/server.py > results/linux.log 2>&1 &
sleep 2; parec -d test.monitor --format=s16le --rate=48000 --channels=1 --latency-msec=50 > /tmp/sound.raw 2>/dev/null &
sleep 3                                                 # the recorder needs a moment
timeout 300 build/linux/x64/release/bundle/player_test > /tmp/app.log 2>&1 &
APP=$!; k=0
while kill -0 $APP 2>/dev/null; do
  if [ "$(grep -c '^SHOT' results/linux.log)" -gt $k ]; then k=$((k+1)); sleep .8; import -window root results/linux-$k.png; fi
  sleep .3
done
END=$(date +%s.%N); tail -5 /tmp/app.log; python3 server/tones.py /tmp/sound.raw "$END" results/linux.json
