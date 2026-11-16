use crate::cli::Args;
use crate::mkv::MkvConfig;
use crate::mkv::StreamInfo;

fn is_lossless_audio(stream: &StreamInfo) -> bool {
    if stream.codec_type != "audio" {
        return false;
    }
    
    let lossless_codecs = ["truehd", "pcm_s16be", "pcm_s24be", "pcm_s16le", "pcm_s24le", "pcm_bluray"];
    for codec in lossless_codecs {
        if stream.codec_name.contains(codec) {
            return true;
        }
    }
    
    // handle special case of dts being lossy or lossless.
    if stream.codec_name == "dts" {
        if let Some(profile) = &stream.profile {
            if profile.contains("DTS-HD MA") || profile.contains("DTS:X") {
                return true;
            }
        }
    }
    
    false
}

fn get_mappings(streams: &Vec<StreamInfo>, custom_map: &Option<Vec<usize>>) -> Vec<String>{
    let mut out_index = 0;
    let mut mappings= Vec::new();

    for stream in streams {
        if let Some(map) = custom_map {
            if !map.contains(&stream.index) {
                continue;
            }
        }
        
        match stream.codec_type.as_str() {
            "audio" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{}", out_index));

                // Translate your $FlacPredicate logic here
                if is_lossless_audio(&stream) {
                    mappings.push("flac".to_string());
                } else {
                    mappings.push("copy".to_string());
                    mappings.push(format!("-map_metadata:s:{}", out_index));
                    mappings.push(format!("0:s:{}", stream.index));
                }
                out_index += 1;
            }
            "video" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{}", out_index));
                mappings.push("libsvtav1".to_string());
                out_index += 1;
            }
            "subtitle" => {
                mappings.push("-map".to_string());
                mappings.push(format!("0:{}", stream.index));
                mappings.push(format!("-c:{}", out_index));
                mappings.push("copy".to_string());
                mappings.push(format!("-map_metadata:s:{}", out_index));
                mappings.push(format!("0:s:{}", stream.index));
                out_index += 1;
            }
            _ => {
                // Ignore unknown or unhandled stream types
            }
        }
    }
    
    mappings
}

pub fn invoke_ffmpeg(config: &MkvConfig, args: &Args) {
    // start and stop times
    let mut times: Vec<&str> = Vec::new();
    if let Some(start) = &args.start {
        times.push("-ss");
        times.push(start);
    }

    if let Some(stop) = &args.stop {
        times.push("-to");
        times.push(stop);
    }
    
    let mut svt_params = Vec::new();
    svt_params.push(format!("preset={}", &args.preset));
    svt_params.push("enable-tf=0".to_string());
    svt_params.push("enable-qm=1".to_string());
    svt_params.push("qm-min=0".to_string());
    svt_params.push("tune=0".to_string()); // tune for visual quality
    svt_params.push("enable-variance-boost=1".to_string());
    svt_params.push(format!("variance-boost-stength={}", &args.vboost));
    
    if args.sfilm_grain != 0 {
        svt_params.push(format!("film-grain={}", &args.sfilm_grain));
        svt_params.push(format!("film-grain-denoise={}", &args.denoise));
    }
    
    let svt_params = svt_params.join(":");
    
    let mut ffargs: Vec<String> = vec!["-map".to_string(), "0:t?".to_string()];
    
    // deinterlacing
    if args.deinterlace || args.diframe_preserve {
        let mode = if args.diframe_preserve {
            "send_frame"
        } else {
            "send_field"
        };
        
        ffargs.push("-vf".to_string());
        ffargs.push(format!("bwdif=mode={}", mode));
    }
    
    ffargs.push("-force_key_frames".to_string());
    ffargs.push("chapters".to_string());

    ffargs.push("-crf".to_string());
    ffargs.push(args.crf.to_string());
    ffargs.push("-pix_fmt".to_string());
    ffargs.push("yuv420p10le".to_string());
    
    ffargs.push("-disposition:s".to_string());
    ffargs.push("0".to_string());

    ffargs.push("-map_chapters".to_string());
    if times.len() != 0 {
        ffargs.push("-1".to_string());
    } else {
        ffargs.push("0".to_string());
    }
    
    let mut metadata = vec!["-metadata".to_string()];
    metadata.push(format!("ENCODER_SETTINGS=crf={}:{}", args.crf, svt_params));
    
    if args.dry_run {
        print!("ffmpeg ");

        if times.len() != 0 {
            print!("{} ", times.join(" "));
        }
        
        print!("-i {} ", config.input.display());
        print!("{} ", get_mappings(&config.streams, &args.map).join(" "));
        print!("{} ", ffargs.join(" "));
        print!("{} {} ", "-svtav1-params", svt_params);
        print!("{} ", metadata.join(" "));
        println!("{}", config.output.display());
        
        return;
    }
    
    
}