mod cli;
mod mkv;
mod nums;

use std::{fs, io::{self, BufRead, IsTerminal}, path::PathBuf};

use cli::Args;
use clap::Parser;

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
        let files = args.files.unwrap_or_default();
        Box::new(files.into_iter())
    };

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

        println!("Encoding '{}'", path.display());
        file_count += 1;
        total_size += metadata.len();
    }
    println!("File count: {}", file_count);
    println!("Total Size: {}", nums::human_readable(total_size));
}
