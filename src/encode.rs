use crate::cli::Args;
use crate::mkv::{MkvConfig, StreamInfo};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Codecs the PowerShell script converts to FLAC.
/// DTS converts only when the profile is exactly DTS-HD MA.
fn is_lossless_audio(stream: &StreamInfo) -> bool {
    if stream.codec_type != "audio" {
        return false;
    }

    match stream.codec_name.as_str() {
        "truehd" | "pcm_s16be" | "pcm_s24be" | "pcm_s16le" | "pcm_s24le" | "pcm_bluray" => true,
        "dts" => stream.profile.as_deref() == Some("DTS-HD MA"),
        _ => false,
    }
}

fn get_mappings(streams: &[StreamInfo], custom_map: &Option<Vec<usize>>) -> Vec<String> {
    let mut out_index = 0;
    let mut mappings = Vec::new();

    for stream in streams {
        if let Some(map) = custom_map
            && !map.contains(&stream.index)
        {
            continue;
        }

        match stream.codec_type.as_str() {
            "audio" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{out_index}"));

                if is_lossless_audio(stream) {
                    mappings.push("flac".to_string());
                } else {
                    mappings.push("copy".to_string());
                    mappings.push(format!("-map_metadata:s:{out_index}"));
                    mappings.push(format!("0:s:{}", stream.index));
                }
                out_index += 1;
            }
            "video" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{out_index}"));
                mappings.push("libsvtav1".to_string());
                out_index += 1;
            }
            "subtitle" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{out_index}"));
                mappings.push("copy".to_string());
                mappings.push(format!("-map_metadata:s:{out_index}"));
                mappings.push(format!("0:s:{}", stream.index));
                out_index += 1;
            }
            _ => {}
        }
    }

    mappings
}

fn svt_params(args: &Args) -> String {
    let mut params = vec![
        format!("preset={}", args.preset),
        "enable-tf=0".to_string(),
        "enable-qm=1".to_string(),
        "qm-min=0".to_string(),
        "tune=0".to_string(),
        "enable-variance-boost=1".to_string(),
        format!("variance-boost-strength={}", args.vboost),
    ];

    if args.sfilm_grain != 0 {
        params.push(format!("film-grain={}", args.sfilm_grain));
        params.push(format!("film-grain-denoise={}", args.denoise));
    }

    params.join(":")
}

fn is_interlaced_order(order: &str) -> bool {
    const ORDERS: [&str; 4] = ["tt", "bb", "tb", "bt"];
    ORDERS.iter().any(|known| order.eq_ignore_ascii_case(known))
}

/// Field orders of mapped video streams that ffprobe marked interlaced.
fn interlaced_field_orders<'a>(
    streams: &'a [StreamInfo],
    custom_map: &Option<Vec<usize>>,
) -> Vec<&'a str> {
    let mut orders: Vec<&str> = Vec::new();
    for stream in streams {
        if stream.codec_type != "video" {
            continue;
        }
        if let Some(map) = custom_map
            && !map.contains(&stream.index)
        {
            continue;
        }
        let Some(order) = stream.field_order.as_deref() else {
            continue;
        };
        if !is_interlaced_order(order) {
            continue;
        }
        if orders.iter().any(|seen| seen.eq_ignore_ascii_case(order)) {
            continue;
        }
        orders.push(order);
    }
    orders
}

struct Deinterlace {
    mode: &'static str,
    automatic: bool,
}

fn deinterlace(config: &MkvConfig, args: &Args) -> Option<Deinterlace> {
    // An explicit progressive batch wins over interlaced metadata.
    if args.progressive {
        return None;
    }
    if args.diframe_preserve {
        return Some(Deinterlace {
            mode: "send_frame",
            automatic: false,
        });
    }
    if args.deinterlace {
        return Some(Deinterlace {
            mode: "send_field",
            automatic: false,
        });
    }
    if interlaced_field_orders(&config.streams, &args.map).is_empty() {
        return None;
    }
    Some(Deinterlace {
        mode: "send_field",
        automatic: true,
    })
}

fn ffmpeg_args(config: &MkvConfig, args: &Args) -> Vec<String> {
    let mut ffargs = Vec::new();
    ffargs.push("-hide_banner".to_string());

    if let Some(start) = &args.start {
        ffargs.push("-ss".to_string());
        ffargs.push(start.clone());
    }
    if let Some(stop) = &args.stop {
        ffargs.push("-to".to_string());
        ffargs.push(stop.clone());
    }

    ffargs.push("-i".to_string());
    ffargs.push(config.input.display().to_string());
    ffargs.extend(get_mappings(&config.streams, &args.map));

    ffargs.push("-map".to_string());
    ffargs.push("0:t?".to_string());

    if let Some(deinterlace) = deinterlace(config, args) {
        ffargs.push("-vf".to_string());
        ffargs.push(format!("bwdif=mode={}", deinterlace.mode));
    }

    if !args.no_force_keyframes {
        ffargs.push("-force_key_frames".to_string());
        ffargs.push("chapters".to_string());
    }

    let svt_params = svt_params(args);
    ffargs.push("-crf".to_string());
    ffargs.push(args.crf.to_string());
    ffargs.push("-pix_fmt".to_string());
    ffargs.push("yuv420p10le".to_string());
    ffargs.push("-svtav1-params".to_string());
    ffargs.push(svt_params.clone());
    ffargs.push("-disposition:s".to_string());
    ffargs.push("0".to_string());

    let trimming = args.start.is_some() || args.stop.is_some();
    ffargs.push("-map_chapters".to_string());
    ffargs.push(if trimming { "-1" } else { "0" }.to_string());

    ffargs.push("-metadata".to_string());
    ffargs.push(format!("ENCODER_SETTINGS=crf={}:{}", args.crf, svt_params));
    ffargs.push(config.output.display().to_string());
    ffargs
}

fn quote_arg(arg: &str) -> String {
    if arg.contains(char::is_whitespace) {
        format!("'{}'", arg.replace('\'', r"'\''"))
    } else {
        arg.to_string()
    }
}

fn format_command(args: &[String]) -> String {
    let mut line = String::from("ffmpeg");
    for arg in args {
        line.push(' ');
        line.push_str(&quote_arg(arg));
    }
    line
}

pub fn run(config: &MkvConfig, args: &Args) -> Result<(), String> {
    if let Some(deinterlace) = deinterlace(config, args)
        && deinterlace.automatic
    {
        let orders = interlaced_field_orders(&config.streams, &args.map);
        eprintln!(
            "Interlaced video in '{}' ({}); deinterlacing with bwdif mode={}.",
            config.input.display(),
            orders.join(", "),
            deinterlace.mode
        );
    }

    let ffargs = ffmpeg_args(config, args);
    if args.dry_run {
        println!("{}", format_command(&ffargs));
        return Ok(());
    }

    let status = Command::new("ffmpeg")
        .args(&ffargs)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to execute ffmpeg: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg exited with {status}"))
    }
}

fn error_log_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push("_errors.log");
    PathBuf::from(name)
}

pub fn verify(path: &Path, hwaccel: bool) -> bool {
    print!("Checking '{}'... ", path.display());
    let _ = io::stdout().flush();

    let log_path = error_log_path(path);
    let log_file = match File::create(&log_path) {
        Ok(file) => file,
        Err(e) => {
            println!("[ERROR]");
            eprintln!("Error creating '{}': {e}", log_path.display());
            return false;
        }
    };
    let stderr = match log_file.try_clone() {
        Ok(file) => file,
        Err(e) => {
            println!("[ERROR]");
            eprintln!("Error preparing '{}': {e}", log_path.display());
            return false;
        }
    };

    let mut cmd = Command::new("ffmpeg");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr))
        .arg("-hide_banner")
        .arg("-v")
        .arg("error");
    if hwaccel {
        cmd.arg("-hwaccel").arg("auto");
    }
    cmd.arg("-i").arg(path).args(["-f", "null", "-"]);

    if let Err(e) = cmd.status() {
        println!("[ERROR]");
        eprintln!("Failed to execute ffmpeg: {e}");
        return false;
    }

    let empty = fs::metadata(&log_path).is_ok_and(|meta| meta.len() == 0);
    if empty {
        println!("[OK]");
        let _ = fs::remove_file(&log_path);
        true
    } else {
        println!("[ERROR]");
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn stream(
        index: usize,
        codec_type: &str,
        codec_name: &str,
        profile: Option<&str>,
    ) -> StreamInfo {
        StreamInfo {
            index,
            codec_name: codec_name.to_string(),
            codec_type: codec_type.to_string(),
            profile: profile.map(str::to_string),
            field_order: None,
        }
    }

    fn with_field_order(mut stream: StreamInfo, order: &str) -> StreamInfo {
        stream.field_order = Some(order.to_string());
        stream
    }

    fn sample_args() -> Args {
        Args {
            crf: 18,
            preset: 4,
            vboost: 2,
            sfilm_grain: 0,
            denoise: 0,
            map: None,
            start: None,
            stop: None,
            deinterlace: false,
            diframe_preserve: false,
            progressive: false,
            no_force_keyframes: false,
            hwaccel: false,
            verify_only: false,
            skip_verify: false,
            dry_run: false,
            files: None,
        }
    }

    #[test]
    fn lossless_maps_to_flac_and_lossy_copies() {
        let cases = [
            ("truehd", None, true),
            ("pcm_s16le", None, true),
            ("pcm_s24le", None, true),
            ("pcm_s16be", None, true),
            ("pcm_s24be", None, true),
            ("pcm_bluray", None, true),
            ("dts", Some("DTS-HD MA"), true),
            ("dts", Some("DTS"), false),
            ("dts", Some("DTS:X"), false),
            ("dts", None, false),
            ("aac", None, false),
            ("nottruehd", None, false),
        ];

        for (codec, profile, lossless) in cases {
            let streams = vec![stream(1, "audio", codec, profile)];
            assert_eq!(
                is_lossless_audio(&streams[0]),
                lossless,
                "{codec} {profile:?}"
            );

            let mappings = get_mappings(&streams, &None);
            if lossless {
                assert!(
                    mappings.contains(&"flac".to_string()),
                    "{codec} should become flac: {mappings:?}"
                );
                assert!(
                    !mappings.iter().any(|arg| arg.starts_with("-map_metadata")),
                    "{codec} should not copy metadata: {mappings:?}"
                );
            } else {
                assert!(
                    mappings.contains(&"copy".to_string()),
                    "{codec} should be copied: {mappings:?}"
                );
                assert!(
                    mappings.iter().any(|arg| arg.starts_with("-map_metadata")),
                    "{codec} should copy metadata: {mappings:?}"
                );
            }
        }

        assert!(!is_lossless_audio(&stream(0, "video", "truehd", None)));
    }

    #[test]
    fn custom_map_keeps_output_indexes_contiguous() {
        let streams = vec![
            stream(0, "video", "h264", None),
            stream(1, "audio", "aac", None),
            stream(2, "audio", "truehd", None),
            stream(3, "subtitle", "subrip", None),
            stream(4, "attachment", "ttf", None),
        ];
        let custom = Some(vec![0, 2, 3]);
        let mappings = get_mappings(&streams, &custom);

        assert_eq!(
            mappings,
            vec![
                "-map",
                "0:0",
                "-c:0",
                "libsvtav1",
                "-map",
                "0:2",
                "-c:1",
                "flac",
                "-map",
                "0:3",
                "-c:2",
                "copy",
                "-map_metadata:s:2",
                "0:s:3",
            ]
        );
    }

    #[test]
    fn command_uses_one_arg_list() {
        let config = MkvConfig {
            input: PathBuf::from("my movie.mkv"),
            output: PathBuf::from("my movie-reenc.mkv"),
            streams: vec![stream(0, "video", "h264", None)],
        };
        let mut args = sample_args();
        let ffargs = ffmpeg_args(&config, &args);

        let params = svt_params(&args);
        assert_eq!(ffargs.first().map(String::as_str), Some("-hide_banner"));
        assert_eq!(
            ffargs.last().map(String::as_str),
            Some("my movie-reenc.mkv")
        );
        assert!(
            ffargs
                .windows(2)
                .any(|pair| pair[0] == "-svtav1-params" && pair[1] == params)
        );
        assert!(params.contains("variance-boost-strength=2"));
        assert!(!params.contains("stength"));
        assert!(!params.contains("film-grain"));
        assert!(
            ffargs
                .windows(2)
                .any(|pair| pair[0] == "-force_key_frames" && pair[1] == "chapters")
        );
        assert!(
            ffargs
                .windows(2)
                .any(|pair| pair[0] == "-map_chapters" && pair[1] == "0")
        );
        assert!(!ffargs.iter().any(|arg| arg.contains("bwdif")));

        let printed = format_command(&ffargs);
        assert!(printed.starts_with("ffmpeg "));
        assert!(printed.contains("'my movie.mkv'"));
        assert!(printed.contains("'my movie-reenc.mkv'"));

        args.no_force_keyframes = true;
        args.start = Some("00:01:00".to_string());
        args.deinterlace = true;
        args.diframe_preserve = true;
        args.sfilm_grain = 8;
        args.denoise = 1;
        let ffargs = ffmpeg_args(&config, &args);
        let params = svt_params(&args);
        assert!(!ffargs.iter().any(|arg| arg == "-force_key_frames"));
        assert!(
            ffargs
                .windows(2)
                .any(|pair| pair[0] == "-ss" && pair[1] == "00:01:00")
        );
        assert!(
            ffargs
                .windows(2)
                .any(|pair| pair[0] == "-map_chapters" && pair[1] == "-1")
        );
        assert!(ffargs.iter().any(|arg| arg == "bwdif=mode=send_frame"));
        assert!(params.contains("film-grain=8"));
        assert!(params.contains("film-grain-denoise=1"));
    }

    fn config_with(streams: Vec<StreamInfo>) -> MkvConfig {
        MkvConfig {
            input: PathBuf::from("show.mkv"),
            output: PathBuf::from("show-reenc.mkv"),
            streams,
        }
    }

    #[test]
    fn interlaced_video_uses_send_field_without_a_flag() {
        for order in ["tt", "bb", "tb", "bt", "TT"] {
            let config = config_with(vec![with_field_order(
                stream(0, "video", "mpeg2video", None),
                order,
            )]);
            let ffargs = ffmpeg_args(&config, &sample_args());
            assert!(
                ffargs.iter().any(|arg| arg == "bwdif=mode=send_field"),
                "{order} should deinterlace: {ffargs:?}"
            );
        }
    }

    #[test]
    fn progressive_and_unknown_video_is_left_alone() {
        for order in [None, Some("progressive"), Some("unknown"), Some("")] {
            let mut video = stream(0, "video", "h264", None);
            video.field_order = order.map(str::to_string);
            let config = config_with(vec![
                video,
                with_field_order(stream(1, "audio", "aac", None), "tt"),
            ]);
            let ffargs = ffmpeg_args(&config, &sample_args());
            assert!(
                !ffargs.iter().any(|arg| arg.contains("bwdif")),
                "{order:?} should not deinterlace: {ffargs:?}"
            );
        }
    }

    #[test]
    fn progressive_flag_skips_interlaced_video() {
        let config = config_with(vec![with_field_order(
            stream(0, "video", "mpeg2video", None),
            "tt",
        )]);
        let mut args = sample_args();
        args.progressive = true;
        let ffargs = ffmpeg_args(&config, &args);
        assert!(!ffargs.iter().any(|arg| arg.contains("bwdif")));
    }

    #[test]
    fn deinterlace_flags_apply_even_when_video_is_progressive() {
        let config = config_with(vec![with_field_order(
            stream(0, "video", "h264", None),
            "progressive",
        )]);

        let mut send_field = sample_args();
        send_field.deinterlace = true;
        let ffargs = ffmpeg_args(&config, &send_field);
        assert!(ffargs.iter().any(|arg| arg == "bwdif=mode=send_field"));

        let mut send_frame = sample_args();
        send_frame.diframe_preserve = true;
        let ffargs = ffmpeg_args(&config, &send_frame);
        assert!(ffargs.iter().any(|arg| arg == "bwdif=mode=send_frame"));
    }

    #[test]
    fn only_mapped_video_decides_deinterlace() {
        let streams = vec![
            with_field_order(stream(0, "video", "mpeg2video", None), "bb"),
            with_field_order(stream(1, "video", "h264", None), "progressive"),
        ];
        let config = config_with(streams);

        let mut progressive_only = sample_args();
        progressive_only.map = Some(vec![1]);
        let ffargs = ffmpeg_args(&config, &progressive_only);
        assert!(!ffargs.iter().any(|arg| arg.contains("bwdif")));

        let mut interlaced_only = sample_args();
        interlaced_only.map = Some(vec![0]);
        let ffargs = ffmpeg_args(&config, &interlaced_only);
        assert!(ffargs.iter().any(|arg| arg == "bwdif=mode=send_field"));
    }
}
