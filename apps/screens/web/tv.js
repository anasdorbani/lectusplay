'use strict';
// What this TV is, which keys its remote has, and what it can play. From the makers' own lists: docs/screens.md.

const Tv = (() => {
  const ua = navigator.userAgent, engine = +((/Chrome\/(\d+)/.exec(ua) || [])[1] || 0), tizen = parseFloat((/Tizen (\d+(\.\d+)?)/.exec(ua) || [])[1] || 0);
  const lg = /Web0S|webOS/.test(ua) && !tizen;
  const video = document.createElement('video'), can = t => !!video.canPlayType(t);
  const KEYS = {
    37: 'left', 38: 'up', 39: 'right', 40: 'down', 13: 'ok', 461: 'back', 10009: 'back', 27: 'back', 8: 'erase',
    415: 'play', 19: 'pause', 10252: 'toggle', 179: 'toggle', 413: 'stop', 412: 'rewind', 417: 'forward', 427: 'next', 428: 'previous', 33: 'next', 34: 'previous'
  };

  const lines = (property, value) => ({ Condition: property === 'VideoRangeType' ? 'EqualsAny' : 'LessThanEqual', Property: property, Value: String(value), IsRequired: false });
  const file = (container, pictures, sounds) => ({ Type: 'Video', Container: container, VideoCodec: pictures, AudioCodec: sounds });

  /** What it plays as a file. DTS and TrueHD are never in it: such a film would play without sound, and no TV says so. */
  function files() {
    if (lg) {
      const av1 = engine >= 68 ? ',av1' : '', opus = engine >= 108 ? ',opus' : '';
      return [
        file('mkv', 'h264,hevc,vp8,vp9,mpeg4,mpeg2video' + av1, 'aac,ac3,eac3,mp3' + opus),
        file('mp4', 'h264,hevc,mpeg4' + av1, 'aac,ac3,eac3,mp3'),
        file('ts', 'h264,hevc,mpeg2video', 'aac,ac3,eac3,mp3')
      ].concat(webm());
    }
    if (tizen) {
      const av1 = tizen >= 5.5 ? ',av1' : '';
      return [file('mkv', 'h264,hevc,vp8,vp9' + av1, 'aac,ac3,eac3,mp3,opus,vorbis'), file('mp4', 'h264,hevc' + av1, 'aac,ac3,eac3,mp3'), file('ts', 'h264,hevc', 'aac,ac3,eac3,mp3')].concat(webm());
    }
    const p = [['h264', 'avc1.640028'], ['hevc', 'hvc1.1.6.L120.B0'], ['av1', 'av01.0.08M.08'], ['vp9', 'vp09.00.40.08']].filter(c => can('video/mp4; codecs="' + c[1] + '"')).map(c => c[0]);
    return (p.length ? [file('mp4', p.join(), 'aac,mp3')] : []).concat(webm());
  }
  function webm() {
    const p = ['vp8', 'vp9'].filter(c => can('video/webm; codecs="' + c + '"'));
    return p.length ? [file('webm', p.join(), 'opus,vorbis')] : [];
  }
  /** And what in pieces, which is how Home sends what it had to change. */
  function pieces(step) {
    const to = (container, pictures, sounds) => [{ Type: 'Video', Container: container, Protocol: 'hls', VideoCodec: pictures, AudioCodec: sounds, Context: 'Streaming' }];
    if (step > 1) return to('ts', 'h264', 'aac');
    // Pieces of mp4 are for the TVs since 2020 (webOS 5) and since 2018 (Tizen 4).
    if (lg && engine < 68 || tizen && tizen < 4) return to('ts', 'h264', 'aac,ac3,eac3');
    if (lg || tizen) return to('mp4', 'h264,hevc', 'aac,ac3,eac3');
    return can('application/vnd.apple.mpegurl') ? to('mp4', 'h264', 'aac') : [];
  }
  /** `step` grows each time the TV could not play what it got: 1 no file as it is, 2 only what every TV plays. `most`: no larger than this (quality.js). */
  function profile(step, most) {
    const limits = (codec, l) => ({ Type: 'Video', Codec: codec, Conditions: l }), few = step > 1, hdr = lg ? 'SDR|HDR10|HDR10Plus|HLG|DOVIWithHDR10' : tizen ? 'SDR|HDR10|HDR10Plus|HLG' : 'SDR';
    const high = Math.min(few ? 1080 : 2160, most ? most[0] : 2160), size = [lines('Width', Math.ceil(high * 16 / 9)), lines('Height', high)];
    return {
      MaxStreamingBitrate: Math.min(few ? 12e6 : lg || tizen ? 60e6 : 40e6, most ? most[1] : 60e6),
      DirectPlayProfiles: step ? [] : files(),
      TranscodingProfiles: pieces(step),
      CodecProfiles: [
        limits('h264', size.concat(lines('VideoLevel', few ? 41 : 51), lines('VideoBitDepth', 8))),
        limits('hevc', size.concat(lines('VideoLevel', 153), lines('VideoBitDepth', 10), lines('VideoRangeType', hdr))),
        limits('av1', size.concat(lines('VideoBitDepth', 10), lines('VideoRangeType', hdr))),
        limits('vp9', size.concat(lines('VideoRangeType', hdr))),
        // Another sound of a film cannot be chosen in the TV's own player: Home gives it as the only one.
        { Type: 'VideoAudio', Conditions: [lines('AudioChannels', 6), { Condition: 'Equals', Property: 'IsSecondaryAudio', Value: 'false', IsRequired: false }] }
      ],
      SubtitleProfiles: [{ Format: 'vtt', Method: 'External' }]
    };
  }
  /** Samsung gives the keys for playing only to who asks for them. */
  function keys() {
    try { window.tizen.tvinputdevice.registerKeyBatch(['MediaPlayPause', 'MediaPlay', 'MediaPause', 'MediaStop', 'MediaRewind', 'MediaFastForward', 'ChannelUp', 'ChannelDown', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']); } catch (e) { /* another TV, or the frame did it */ }
  }
  function key(code) {
    if (code >= 48 && code <= 57) return String(code - 48);
    if (code >= 96 && code <= 105) return String(code - 96);
    return KEYS[code] || '';
  }
  return { profile, keys, key, tv: lg || !!tizen, name: lg ? 'LG TV' : tizen ? 'Samsung TV' : 'TV' };
})();
