//! The ways through a computer: all on the graphics chip, some of it, or nothing.

use crate::tools::Has;
use crate::{Hardware, Picture, Range, Stream};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Chip {
    /// The processor alone.
    Software,
    Vaapi,
    Qsv,
    Nvenc,
    VideoToolbox,
    Amf,
}

impl Chip {
    pub fn name(self) -> &'static str {
        match self {
            Chip::Software => "software",
            Chip::Vaapi => "vaapi",
            Chip::Qsv => "qsv",
            Chip::Nvenc => "nvenc",
            Chip::VideoToolbox => "videotoolbox",
            Chip::Amf => "amf",
        }
    }
    pub(crate) fn encoder(self, codec: &str) -> String {
        match self {
            Chip::Software => if codec == "hevc" { "libx265" } else { "libx264" }.into(),
            c => format!("{codec}_{}", c.name()),
        }
    }
    /// Those that this kind of computer can have, the best first.
    pub(crate) fn all(h: Hardware, has: &Has) -> Vec<Chip> {
        let l = match h {
            Hardware::Off => vec![],
            Hardware::Vaapi => vec![Chip::Vaapi],
            Hardware::Qsv => vec![Chip::Qsv],
            Hardware::Nvenc => vec![Chip::Nvenc],
            Hardware::VideoToolbox => vec![Chip::VideoToolbox],
            Hardware::Amf => vec![Chip::Amf],
            Hardware::Auto if cfg!(target_os = "macos") => vec![Chip::VideoToolbox],
            Hardware::Auto if cfg!(windows) => vec![Chip::Nvenc, Chip::Qsv, Chip::Amf],
            Hardware::Auto => vec![Chip::Nvenc, Chip::Qsv, Chip::Vaapi],
        };
        l.into_iter().filter(|c| has.encoder(&c.encoder("h264"))).collect()
    }
}

/// What makes HDR normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tone {
    /// The part of the chip for pictures. On Intel it only knows HDR10.
    Chip,
    OpenCl,
    Placebo,
    Software,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Way {
    pub chip: Chip,
    /// The chip decodes, too.
    pub decode: bool,
    pub tone: Tone,
}

pub(crate) const NOTHING: Way = Way { chip: Chip::Software, decode: false, tone: Tone::Software };

impl Way {
    pub fn words(&self) -> String {
        match self {
            Way { chip: Chip::Software, .. } => "software".into(),
            Way { chip, decode: true, .. } => chip.name().into(),
            Way { chip, .. } => format!("{}, decoded in software", chip.name()),
        }
    }
    /// What is needed before the film: devices, and who decodes.
    pub fn before(&self, device: &str, threads: u32) -> Vec<String> {
        let device = if device.is_empty() { "/dev/dri/renderD128" } else { device };
        let mut l: Vec<String> = vec![];
        let mut put = |s: &str| l.extend(s.split(' ').map(str::to_string));
        let vaapi = format!("-init_hw_device vaapi=va:{device}");
        match self.chip {
            Chip::Software => {}
            Chip::Qsv if cfg!(windows) => put("-init_hw_device d3d11va=dx:,vendor=0x8086 -init_hw_device qsv=qs@dx"),
            Chip::Qsv => {
                put(&vaapi);
                put("-init_hw_device qsv=qs@va");
            }
            Chip::Vaapi => put(&vaapi),
            Chip::Nvenc => put("-init_hw_device cuda=cu:0"),
            Chip::VideoToolbox => put("-init_hw_device videotoolbox=vt"),
            Chip::Amf => put("-init_hw_device d3d11va=dx:,vendor=0x1002"),
        }
        let name = match self.chip {
            Chip::Qsv if cfg!(windows) => "qs",
            Chip::Qsv | Chip::Vaapi => "va",
            Chip::Nvenc => "cu",
            Chip::VideoToolbox => "vt",
            _ => "dx",
        };
        match self.tone {
            Tone::OpenCl => put(&format!("-init_hw_device opencl=ocl@{}", if matches!(self.chip, Chip::Nvenc) { "cu" } else { name })),
            Tone::Placebo => put(&format!("-init_hw_device vulkan=vk@{name}")),
            _ => {}
        }
        if self.chip != Chip::Software && self.chip != Chip::Amf {
            // Vulkan only begins on the device of the filters.
            put(&format!("-filter_hw_device {}", if self.tone == Tone::Placebo { "vk" } else { name }));
        }
        if self.decode {
            match self.chip {
                Chip::Qsv if cfg!(windows) => put("-hwaccel d3d11va -hwaccel_output_format d3d11 -hwaccel_device dx"),
                Chip::Qsv | Chip::Vaapi => put("-hwaccel vaapi -hwaccel_output_format vaapi -hwaccel_device va"),
                Chip::Nvenc => put("-hwaccel cuda -hwaccel_output_format cuda -hwaccel_device cu"),
                Chip::VideoToolbox => put("-hwaccel videotoolbox -hwaccel_output_format videotoolbox_vld -hwaccel_device vt"),
                // Its pictures go through memory, which every version of it can do.
                Chip::Amf => put("-hwaccel d3d11va -hwaccel_device dx"),
                Chip::Software => {}
            }
        }
        if threads > 0 {
            put(&format!("-threads {threads}"));
        }
        l
    }
}

/// What is done with the pictures between decoding and encoding.
pub(crate) struct Chain<'a> {
    pub way: Way,
    pub has: &'a Has,
    pub from: &'a Stream,
    pub to: &'a Picture,
    /// Nothing before this, in seconds.
    pub start: f64,
    /// What draws the words, on pictures in memory.
    pub burn: Option<Burn>,
}
pub(crate) enum Burn {
    /// A filter such as "subtitles=...".
    Text(String),
    /// Where the pictures of words come from: "0:4".
    Picture(String),
}

impl Chain<'_> {
    /// For `-filter_complex`: the input is `source` ("0:0"), the output `[v]`.
    pub fn words(&self, source: &str) -> String {
        let w = &self.way;
        let chip = w.chip;
        let soft_only = matches!(chip, Chip::Software | Chip::Amf);
        let hdr = self.from.range != Range::Sdr;
        let map = hdr && self.to.tone_map;
        let ten_in = self.from.bits > 8;
        let mut l: Vec<String> = vec![];
        let memory = |ten: bool| if ten { "p010le" } else { "nv12" };
        let up = if w.tone == Tone::Placebo { "hwupload=derive_device=vaapi" } else { "hwupload" };
        // Before it is turned.
        let (wide, high) = if self.from.turn == 90 || self.from.turn == 270 { (self.to.high, self.to.wide) } else { (self.to.wide, self.to.high) };
        let trim = (self.start > 0.).then(|| format!("trim=start={}", self.start));
        let fps = (self.to.fps > 0.).then(|| format!("fps={}", self.to.fps));
        // The soft way of mapping needs the pictures in memory.
        let on_chip = !soft_only && !(map && w.tone == Tone::Software);
        if on_chip {
            if !w.decode {
                l.push(format!("format={},{up}", memory(ten_in)));
            }
            l.extend(self.on_chip(wide, high, map, trim, fps));
        } else {
            if w.decode && !soft_only {
                l.push(format!("hwdownload,format={}", memory(ten_in)));
            }
            if self.to.deinterlace {
                l.push(if self.has.filter("bwdif") { "bwdif=mode=send_frame:deint=interlaced" } else { "yadif=mode=send_frame:deint=interlaced" }.into());
            }
            l.extend(trim);
            l.extend(fps);
            if (wide, high) != (self.from.wide, self.from.high) {
                l.push(format!("scale={wide}:{high}:flags=bilinear"));
            }
            if map {
                l.push(soft_tone(self.has));
            }
            l.push(format!("format={}", if self.to.ten { "yuv420p10le" } else { "yuv420p" }));
        }
        let mut here = on_chip;
        if self.from.turn != 0 || self.burn.is_some() {
            if on_chip {
                l.push(format!("hwdownload,format={}", memory(self.to.ten)));
                here = false;
            }
            match self.from.turn {
                90 => l.push("transpose=clock".into()),
                180 => l.push("hflip,vflip".into()),
                270 => l.push("transpose=cclock".into()),
                _ => {}
            }
        }
        let mut end: Vec<String> = vec!["setsar=1".into()];
        if !here && !soft_only {
            end.push(format!("format={},{up}", memory(self.to.ten)));
        } else if chip == Chip::Amf {
            end.push(format!("format={}", memory(self.to.ten)));
        }
        if chip == Chip::Qsv && !cfg!(windows) {
            end.push("hwmap=derive_device=qsv,format=qsv".into());
        }
        match &self.burn {
            Some(Burn::Picture(s)) => format!(
                "[{source}]{}[a];[{s}]scale={}:{}:force_original_aspect_ratio=decrease:flags=fast_bilinear[b];[a][b]overlay=x=(W-w)/2:y=H-h:eof_action=pass:repeatlast=0:format={},{}[v]",
                l.join(","),
                self.to.wide,
                self.to.high,
                if self.to.ten { "yuv420p10" } else { "yuv420" },
                end.join(",")
            ),
            x => {
                if let Some(Burn::Text(f)) = x {
                    l.push(f.clone());
                }
                l.extend(end);
                format!("[{source}]{}[v]", l.join(","))
            }
        }
    }

    fn on_chip(&self, wide: u32, high: u32, map: bool, trim: Option<String>, fps: Option<String>) -> Vec<String> {
        let mut l: Vec<String> = vec![];
        let out = if self.to.ten { "p010" } else { "nv12" };
        let between = if map { "p010" } else { out };
        let bt709 = "p=bt709:t=bt709:m=bt709";
        let better = "tonemap=bt2390:peak=100:desat=0";
        let pass = |l: &mut Vec<String>| {
            l.extend(trim.clone());
            l.extend(fps.clone());
        };
        match self.way.chip {
            Chip::Qsv if cfg!(windows) => {
                if self.way.decode {
                    l.push("hwmap=derive_device=qsv,format=qsv".into());
                }
                pass(&mut l);
                let own = map && self.way.tone == Tone::Chip;
                l.push(format!(
                    "vpp_qsv=w={wide}:h={high}:format={}{}{}",
                    if own { out } else { between },
                    if self.to.deinterlace { ":deinterlace=2" } else { "" },
                    if own { ":tonemap=1" } else { "" }
                ));
                if map && !own {
                    l.push(format!("hwdownload,format=p010le,hwupload=derive_device=opencl,tonemap_opencl=format=nv12:{bt709}:{better},hwdownload,format=nv12,hwupload"));
                }
            }
            Chip::Vaapi | Chip::Qsv => {
                if self.to.deinterlace {
                    l.push("deinterlace_vaapi=rate=frame:auto=1".into());
                }
                pass(&mut l);
                l.push(format!("scale_vaapi=w={wide}:h={high}:format={between}:extra_hw_frames=24"));
                match self.way.tone {
                    _ if !map => {}
                    Tone::OpenCl => l.push(format!("hwmap=derive_device=opencl:mode=read,tonemap_opencl=format=nv12:{bt709}:{better},hwmap=derive_device=vaapi:mode=write:reverse=1,format=vaapi")),
                    Tone::Placebo => l.push("hwmap=derive_device=vulkan,format=vulkan,libplacebo=format=nv12:colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv:tonemapping=bt.2390,hwdownload,format=nv12,hwupload=derive_device=vaapi".into()),
                    _ => l.push(format!("tonemap_vaapi=format=nv12:{bt709}")),
                }
            }
            Chip::Nvenc => {
                if self.to.deinterlace {
                    l.push("yadif_cuda=mode=send_frame:deint=interlaced".into());
                }
                pass(&mut l);
                l.push(format!("scale_cuda=w={wide}:h={high}:format={}", if between == "p010" { "p010" } else { "yuv420p" }));
                if map {
                    l.push(format!("tonemap_cuda=format=yuv420p:{bt709}:{better}"));
                }
            }
            Chip::VideoToolbox => {
                if self.to.deinterlace {
                    l.push("yadif_videotoolbox=mode=send_frame:deint=interlaced".into());
                }
                pass(&mut l);
                l.push(format!("scale_vt=w={wide}:h={high}"));
                if map {
                    l.push(format!("tonemap_videotoolbox=format=nv12:{bt709}:{better}"));
                }
            }
            Chip::Software | Chip::Amf => {}
        }
        l
    }
}

/// The one of Jellyfin is several times faster and knows Dolby Vision 5; the others are in every full ffmpeg.
pub(crate) fn soft_tone(has: &Has) -> String {
    if has.filter("tonemapx") {
        "tonemapx=tonemap=bt2390:desat=0:peak=100:t=bt709:m=bt709:p=bt709:format=yuv420p".into()
    } else if has.filter("zscale") && has.filter("tonemap") {
        "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv".into()
    } else {
        "null".into()
    }
}

/// How the encoder is told what to do. `hurry`: how much this computer has to hurry, 0 to 3.
pub(crate) fn encode(way: Way, to: &Picture, quality: crate::Quality, threads: u32, hurry: u8, live: bool) -> Vec<String> {
    let name = way.chip.encoder(&to.codec);
    let hevc = to.codec == "hevc";
    let bits = to.bits.max(100_000);
    let mut l: Vec<String> = vec!["-c:v".into(), name];
    let mut put = |s: String| l.extend(s.split(' ').map(str::to_string));
    let round = |mean: u64| format!("-b:v {mean} -maxrate {bits} -bufsize {}", bits * 2);
    match way.chip {
        Chip::Software => {
            let good = match quality {
                crate::Quality::Small => 25,
                crate::Quality::Good => 22,
                crate::Quality::Best => 19,
            } + if hevc { 2 } else { 0 };
            let preset = if hevc { ["superfast", "ultrafast", "ultrafast", "ultrafast"] } else { ["veryfast", "superfast", "ultrafast", "ultrafast"] }[hurry.min(3) as usize];
            put(format!("-preset {preset} -crf {good} -maxrate {bits} -bufsize {}", bits * 2));
            if hevc {
                put(format!("-forced-idr 1 -x265-params open-gop=0:scenecut=0:keyint=600:log-level=error{}", if threads > 0 { format!(":pools={threads}") } else { String::new() }));
            } else {
                put(format!("-profile:v high{}", if live { " -sc_threshold 0" } else { "" }));
            }
            if threads > 0 {
                put(format!("-threads:v {threads}"));
            }
        }
        Chip::Vaapi => put(format!("-rc_mode VBR {}", round(bits * 17 / 20))),
        Chip::Qsv => put(format!("-preset veryfast -forced_idr 1 {}", round(bits * 17 / 20))),
        Chip::Nvenc => put(format!("-preset p4 -rc vbr -forced-idr 1 -no-scenecut 1 {}", round(bits * 17 / 20))),
        Chip::VideoToolbox => put(format!("-prio_speed 1 -b:v {bits}")),
        Chip::Amf => put(format!("-quality speed -rc vbr_peak -forced_idr 1 {}", round(bits * 17 / 20))),
    }
    if hevc {
        put(format!("-profile:v {} -tag:v hvc1", if to.ten { "main10" } else { "main" }));
    } else if way.chip != Chip::Software {
        put("-profile:v high".into());
    }
    if live {
        put("-g:v 600".into());
    }
    l
}
