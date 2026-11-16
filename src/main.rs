mod cli;
mod mkv;
mod nums;
mod encode;

use std::{fs, io::{self, BufRead, IsTerminal}, path::PathBuf, time::Instant};

use cli::Args;
use clap::Parser;
use mkv::MkvConfig;

use crate::encode::invoke_ffmpeg;

fn main() {
    let args = Args::parse();
    
    // check if '-' was specified for explicit use of stdin
    let explicit_stdin = match &args.files {
        Some(files) => files.iter().any(|p| p == std::path::Path::new("-")),
        None => false,
    };
    
    let use_stdin = explicit_stdin || (!io::stdin().is_terminal() && args.files.is_none());
    
    // Create a unified iterator that yeilds PathBuf.
    let files_iter: Box<dyn Iterator<Item = PathBuf>> = if use_stdin {
        Box::new(
            io::stdin()
            .lock()
            .lines()
            .map(|line| PathBuf::from(line.expect("Failed to read line from stdin!")))
        )
    } else {
        // Use the files provided via CLI args
        let files = args.files.clone().unwrap_or_default();
        Box::new(files.into_iter())
    };
    
    let now = Instant::now();

    let mut file_count= 0;
    let mut total_size: u64 = 0;
    for path in files_iter {
        // Ensure file exists and accessable.
        let metadata = match fs::metadata(&path) {
            Ok(v) => {
                if !v.is_file() {
                    println!("Error: not a file '{}'", path.display());
                    continue;
                }
                v
            },
            Err(e) => {
                eprintln!("Error: {} '{}'", e, path.display());
                continue;
            },
        };
        
        if !mkv::is_mkv(&path) {
            eprintln!("Error: Not an mkv file. Skipping '{}'", path.display());
            continue;
        }
        
        // Get mkv config streams
        let config = match MkvConfig::new(&path) {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("Error configuring file '{}': {}", path.display(), e);
                continue;
            }
        };

        invoke_ffmpeg(&config, &args);

        file_count += 1;
        total_size += metadata.len();
    }
    
    let elapsed_time = now.elapsed();
    
    // Print summary.
    println!("File count: {}", file_count);
    println!("Total Size: {}", nums::human_readable(total_size));
    println!("Time Elapsed: {}", nums::format_time(elapsed_time.as_secs()));
}
