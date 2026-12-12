use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// CRF value to use. (default: 18)
    #[arg(long, default_value_t = 18)]
    pub crf: i32,

    /// Encoding preset. (default: 4)
    #[arg(long, default_value_t = 4)]
    pub preset: i32,

    /// Variance-Boost value. (default: 2)
    #[arg(long, default_value_t = 2)]
    pub vboost: i32,

    /// Synthetic film grain value. (default: 0 for disabled)
    #[arg(long, default_value_t = 0)]
    pub sfilm_grain: u32,

    /// Denoise value for synthetic film grain. (default: 0)
    #[arg(long, default_value_t = 0)]
    pub denoise: i32,

    /// Custom map of stream indexes
    #[arg(long, value_delimiter = ',')]
    pub map: Option<Vec<usize>>,

    /// Start time. (ffmpeg format)
    #[arg(long)]
    pub start: Option<String>,

    /// Stop time. (ffmpeg format)
    #[arg(long)]
    pub stop: Option<String>,

    /// Deinterlace every file with bwdif in send_field mode.
    #[arg(long)]
    pub deinterlace: bool,

    /// Deinterlace every file with bwdif in send_frame mode.
    #[arg(long)]
    pub diframe_preserve: bool,

    /// All input files are progressive. Do not deinterlace.
    #[arg(long, conflicts_with_all = ["deinterlace", "diframe_preserve"])]
    pub progressive: bool,

    /// Do not place keyframes on chapter markers.
    #[arg(long)]
    pub no_force_keyframes: bool,

    /// Use hardware acceleration when verifying.
    #[arg(long)]
    pub hwaccel: bool,

    /// Skip encoding and only verify the given files.
    #[arg(long)]
    pub verify_only: bool,

    /// Encode without verifying the output.
    #[arg(long)]
    pub skip_verify: bool,

    /// Dry run mode.
    #[arg(short, long)]
    pub dry_run: bool,

    /// MKV files to encode. Pass - to read paths from stdin.
    pub files: Option<Vec<PathBuf>>,
}
