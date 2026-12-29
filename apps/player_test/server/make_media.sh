#!/bin/sh
# Makes the test films: a test pattern, a burned-in counter, and the second written as five black/white squares the app can read back.
set -e
cd "$(dirname "$0")"; mkdir -p media/hls; cd media
D=12
FONT=/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf
bits="drawbox=x=0:y=0:w=500:h=100:color=black:t=fill"
for k in 0 1 2 3 4; do
  bits="$bits,drawbox=x=$((k*100+10)):y=10:w=80:h=80:color=white:t=fill:enable='bitand(floor(t/$((1<<k))),1)'"
done
VF="$bits,drawtext=fontfile=$FONT:text='LECTUSPLAY TEST %{pts\\:hms}':fontsize=60:fontcolor=white:box=1:boxcolor=black:x=(w-tw)/2:y=h-160"
V="-f lavfi -i testsrc2=s=1280x720:r=25:d=$D"
T440="-f lavfi -i sine=440:r=48000:d=$D"
T880="-f lavfi -i sine=880:r=48000:d=$D"
S51="-f lavfi -i aevalsrc=0.4*sin(2*PI*440*t)|0.4*sin(2*PI*440*t)|0.4*sin(2*PI*440*t)|0.05*sin(2*PI*60*t)|0.4*sin(2*PI*440*t)|0.4*sin(2*PI*440*t):c=5.1:s=48000:d=$D"
X="-c:v libx264 -preset veryfast -pix_fmt yuv420p -g 25 -bf 2"
FF="ffmpeg -nostdin -v error -y"
[ -f mp4.mp4 ] || $FF $V $T440 -vf "$VF" $X -c:a aac -ac 2 -movflags +faststart mp4.mp4
C="$FF -i mp4.mp4"
CBR="-c:v libx264 -preset veryfast -g 25 -b:v 1500k -minrate 1500k -maxrate 1500k -bufsize 1500k"
[ -f live_aac.ts ] || $C -t $D $CBR -c:a aac -muxrate 2200k live_aac.ts
[ -f live_mp2.ts ] || $C -t $D $CBR -c:a mp2 -b:a 192k -muxrate 2200k live_mp2.ts
[ -f hls/index.m3u8 ] || $C -c copy -f hls -hls_time 2 -hls_list_size 0 -hls_segment_filename hls/s%d.ts hls/index.m3u8
for a in ac3 eac3 dca truehd; do
  [ -f $a.mkv ] || $FF -i mp4.mp4 $S51 -map 0:v -map 1:a -c:v copy -c:a $a -strict -2 $a.mkv
done
[ -f hevc10.mkv ] || $FF -f lavfi -i testsrc2=s=1920x1080:r=25:d=$D $T440 -vf "$VF,format=yuv420p10le" -c:v libx265 -preset ultrafast -x265-params log-level=error:keyint=25 -c:a aac -ac 2 hevc10.mkv
[ -f hevc4k.mkv ] || $FF -f lavfi -i testsrc2=s=3840x2160:r=25:d=$D $T440 -vf "$VF,format=yuv420p10le" -c:v libx265 -preset ultrafast -b:v 15M -x265-params log-level=error:keyint=25 -c:a aac -ac 2 hevc4k.mkv
if [ ! -f tracks.mkv ]; then
  python3 - <<'P'
t=lambda s,c: f"{s//3600:0{2 if c==',' else 1}d}:{s//60%60:02d}:{s%60:02d}{c}{'000' if c==',' else '00'}"
open('a.srt','w').write(''.join(f"{i+1}\n{t(i,',')} --> {t(i+1,',')}\nSRT line {i}\n\n" for i in range(12)))
open('b.ass','w').write("[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,DejaVu Sans,60,&H0000FFFF,&H0000FFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,0,8,10,10,140,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
 + ''.join(f"Dialogue: 0,{t(i,'.')},{t(i+1,'.')},Default,,0,0,0,,{{\\i1}}ASS line {i}\n" for i in range(12)))
P
  $FF -i mp4.mp4 $T880 -i a.srt -i b.ass -map 0:v -map 0:a -map 1:a -map 2 -map 3 -c:v copy -c:a:0 aac -c:a:1 ac3 -ac 2 -c:s:0 srt -c:s:1 ass \
    -metadata:s:a:0 language=eng -metadata:s:a:1 language=fra -metadata:s:s:0 language=eng -metadata:s:s:1 language=fra tracks.mkv
fi
ls -la . hls
