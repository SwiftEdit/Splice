#!/usr/bin/env bash
# Generates royalty-free demo media (synthetic) for trying out Splice:
# video clips, a stereo music bed, a voice-like track and a 5.1 surround file.
# Usage: scripts/make-demo-media.sh [output-dir]
set -euo pipefail
OUT="${1:-demo-media}"
mkdir -p "$OUT"
FF="ffmpeg -hide_banner -loglevel error -y"
SIZE=1920x1080
R=25

clip() { # name, lavfi video source, seconds, tone frequency
  $FF -f lavfi -i "$2" -f lavfi -i "sine=frequency=$4:sample_rate=48000,volume=1.4" \
      -t "$3" -c:v libx264 -preset veryfast -crf 26 -pix_fmt yuv420p -r $R -c:a aac -b:a 160k -ac 2 "$OUT/$1.mp4"
}

clip "Coast_Aerial_01"  "gradients=s=$SIZE:r=$R:c0=0x0b3d91:c1=0x1fa2ff:c2=0x12d8fa:c3=0xa6ffcb:n=4:speed=0.02,vignette=PI/5" 12 220
clip "Sunset_Drive_02"  "gradients=s=$SIZE:r=$R:c0=0xff512f:c1=0xdd2476:c2=0xf09819:c3=0x2b1055:n=4:speed=0.025" 10 330
clip "Fractal_Dive_03"  "mandelbrot=s=$SIZE:r=$R:maxiter=200:start_scale=2.5:end_scale=0.05,hue=s=1.3" 9 440
clip "City_Lights_04"   "cellauto=s=$SIZE:r=$R:rule=110:scroll=1,negate,colorchannelmixer=rr=0.3:gg=0.7:bb=1.2" 8 550
clip "Forest_Walk_05"   "gradients=s=$SIZE:r=$R:c0=0x134e5e:c1=0x71b280:c2=0x2c5364:c3=0xdce35b:n=4:speed=0.018,vignette=PI/5" 11 260
clip "Bars_Reference"   "smptehdbars=s=$SIZE:r=$R" 5 1000

# Music bed: chord with rhythmic pulse (stereo)
$FF -f lavfi -i "aevalsrc=0.22*sin(2*PI*220*t)*(0.6+0.4*sin(2*PI*2*t))+0.15*sin(2*PI*277.18*t)*(0.5+0.5*sin(2*PI*0.5*t))|0.22*sin(2*PI*329.63*t)*(0.6+0.4*sin(2*PI*2*t+1))+0.15*sin(2*PI*220*t):s=48000:d=40" \
    -c:a pcm_s16le "$OUT/Music_Score.wav"
# Voice-like track: filtered noise with syllable envelope (mono)
$FF -f lavfi -i "anoisesrc=c=pink:r=48000:a=0.5:d=20" -af "bandpass=f=900:w=1200,volume='0.25+0.75*abs(sin(2*PI*3.1*t))*gt(sin(2*PI*0.4*t),-0.3)':eval=frame,volume=28" \
    -ac 1 -c:a pcm_s16le "$OUT/Voice_Over.wav"
# Ambience in 5.1: each speaker its own moving tone, LFE rumble
$FF -f lavfi -i "aevalsrc=0.2*sin(2*PI*300*t)*abs(sin(t))|0.2*sin(2*PI*310*t)*abs(cos(t))|0.15*sin(2*PI*200*t)|0.4*sin(2*PI*45*t)|0.2*sin(2*PI*500*t)*abs(sin(0.7*t))|0.2*sin(2*PI*520*t)*abs(cos(0.7*t)):s=48000:d=30:channel_layout=5.1" \
    -c:a pcm_s16le "$OUT/Ambience_5.1.wav"
# Rain in 7.1.4: ear-level wash, rain drops on the four height speakers, LFE thunder
RAIN="0.05*sin(2*PI*180*t)*abs(sin(0.3*t))"
DROP() { echo "0.18*sin(2*PI*$1*t)*abs(sin(2*PI*$2*t))^40"; }
$FF -f lavfi -i "aevalsrc=$RAIN|$RAIN|0.04*sin(2*PI*150*t)|0.35*sin(2*PI*38*t)*abs(sin(0.4*t))^6|$RAIN|$RAIN|$RAIN|$RAIN|$(DROP 1900 3.1)|$(DROP 2100 2.7)|$(DROP 1700 3.7)|$(DROP 2300 2.3):s=48000:d=24:channel_layout=7.1.4" \
    -c:a pcm_s16le "$OUT/Rain_Atmos_7.1.4.wav"
echo "Demo media written to $OUT"
ls -la "$OUT"
