use serde::Deserialize;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn is_mkv(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        return ext.eq_ignore_ascii_case("mkv");
    }

    mkv_from_header(path)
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

    // Magic byte sequence for Matroska (and WebM) files.
    buffer == [0x1A, 0x45, 0xDF, 0xA3]
}

pub fn output_path(path: &Path) -> PathBuf {
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    // `get` refuses a cut that would split a character. `.mkv` is ASCII, so a
    // matching tail is always a safe character boundary.
    let stem = match file_name.get(file_name.len().saturating_sub(4)..) {
        Some(tail) if tail.eq_ignore_ascii_case(".mkv") => &file_name[..file_name.len() - 4],
        _ => file_name.as_ref(),
    };
    path.with_file_name(format!("{stem}-reenc.mkv"))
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
    /// ffprobe `field_order`. Absent on streams that do not report one.
    #[serde(default)]
    pub field_order: Option<String>,
}

fn get_mkv_streams(path: &Path) -> Result<Vec<StreamInfo>, String> {
    let mut child = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-show_streams",
            "-show_entries",
            "stream=index,codec_name,codec_type,profile,field_order",
            "-print_format",
            "json",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to execute ffprobe: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "ffprobe produced no stdout".to_string())?;

    let parsed = serde_json::from_reader::<_, FFProbeOutput>(stdout);
    let status = child
        .wait()
        .map_err(|e| format!("Failed to wait for ffprobe: {e}"))?;

    if !status.success() {
        return Err(format!("ffprobe exited with status code: {status}"));
    }

    let probe_data = parsed.map_err(|e| format!("Failed to parse ffprobe JSON: {e}"))?;
    Ok(probe_data.streams)
}

pub struct MkvConfig {
    pub input: PathBuf,
    pub output: PathBuf,
    pub streams: Vec<StreamInfo>,
}

impl MkvConfig {
    pub fn new(file: &Path) -> Result<MkvConfig, String> {
        let streams = get_mkv_streams(file)?;
        Ok(MkvConfig {
            input: file.to_path_buf(),
            output: output_path(file),
            streams,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reenc_suffix_replaces_mkv_extension() {
        assert_eq!(
            output_path(Path::new("movie.mkv")),
            PathBuf::from("movie-reenc.mkv")
        );
        assert_eq!(
            output_path(Path::new("movie.MKV")),
            PathBuf::from("movie-reenc.mkv")
        );
        assert_eq!(
            output_path(Path::new("dir/movie.Mkv")),
            PathBuf::from("dir/movie-reenc.mkv")
        );
        assert_eq!(
            output_path(Path::new("xéé")),
            PathBuf::from("xéé-reenc.mkv")
        );
    }

    #[test]
    fn field_order_is_optional() {
        let parsed: FFProbeOutput = serde_json::from_str(
            r#"{"streams":[
                {"index":0,"codec_name":"mpeg2video","codec_type":"video","field_order":"tt"},
                {"index":1,"codec_name":"aac","codec_type":"audio","profile":"LC"}
            ]}"#,
        )
        .unwrap();

        assert_eq!(parsed.streams[0].field_order.as_deref(), Some("tt"));
        assert_eq!(parsed.streams[1].field_order, None);
        assert_eq!(parsed.streams[1].profile.as_deref(), Some("LC"));
    }
}
