use std::{fs::File, path::PathBuf};
use std::io::{self, ErrorKind, Read};
use std::path::Path;
use std::process::Command;
use serde::Deserialize;

pub fn is_mkv(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        if ext.eq_ignore_ascii_case("mkv") {
            return true;
        }
        return false;
    }

    return mkv_from_header(path)
}

fn mkv_from_header(path: &Path) -> bool {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };
    
    let mut buffer = [0u8; 4];
    if file.read_exact(&mut buffer).is_err() {
        return false;
    }
    
    // magic byte sequence for Matroska (and WebM) files
    return buffer == [0x1A, 0x45, 0xDF, 0xA3]
}

fn get_out_path(path: &Path) -> Result<PathBuf, io::Error> {
    // get just the file name, not including full path.
    let stem = path.file_stem()
    .ok_or_else(|| io::Error::new(
        ErrorKind::InvalidInput,
        format!("Path has no file stem: '{}'", path.display())
    ))?;
    
    // get parent directories
    let parent_dirs = path.parent().unwrap_or_else(|| Path::new(""));
    
    // append '_reenc.mkv' to end of stem
    let mut new_filename = stem.to_os_string();
    new_filename.push("_reenc.mkv");

    Ok(parent_dirs.join(new_filename))
}

#[derive(Deserialize, Debug)]
pub struct FFProbeOutput {
    pub streams: Vec<StreamInfo>,
}

#[derive(Deserialize, Debug)]
pub struct StreamInfo {
    pub index: usize,
    pub codec_name: String,
    pub codec_type: String,
    pub profile: Option<String>,
}

fn get_mkv_streams(path: &Path) -> Result<Vec<StreamInfo>, String> {
    let output = Command::new("ffprobe")
    .args([
        "-v", "quiet",
        "-show_streams",
        "-print_format", "json",
    ])
    .arg(path)
    .output()
    .map_err(|e| format!("Failed to execute ffprobe: {}", e))?;
    
    if !output.status.success() {
        return Err(format!(
            "ffprobe exited with status code: {}",
            output.status
        ));
    }
    
    let probe_data: FFProbeOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Failed to parse ffprobe JSON: {}", e))?;
    
    Ok(probe_data.streams)
}


pub struct MkvConfig {
    pub input: PathBuf,
    pub output: PathBuf,
    pub streams: Vec<StreamInfo>,
}

impl MkvConfig {
    pub fn new(file: &Path) -> Result<MkvConfig, String> {
        let input = file.to_path_buf();
        let output = get_out_path(file).map_err(|e| e.to_string())?;
        let streams = get_mkv_streams(file)?;
        
        Ok(MkvConfig {
            input,
            output,
            streams,
        })
    }
}