mod cli;
mod encode;
mod mkv;
mod nums;

use std::fs;
use std::io::{self, BufRead, IsTerminal};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use cli::Args;

#[derive(Default)]
struct Stats {
    processed: u64,
    failed: u64,
    input_bytes: u64,
    output_bytes: u64,
}

fn main() -> ExitCode {
    let mut args = Args::parse();
    warn_if_map_omits_video(&args);

    let explicit_stdin = args
        .files
        .as_ref()
        .is_some_and(|files| files.iter().any(|path| path.as_os_str() == "-"));
    let use_stdin = explicit_stdin || (args.files.is_none() && !io::stdin().is_terminal());
    let files = if use_stdin { None } else { args.files.take() };

    let started = Instant::now();
    let mut stats = Stats::default();

    if use_stdin {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(line) => {
                    let line = line.trim_end_matches('\r');
                    if line.is_empty() {
                        continue;
                    }
                    handle_file(Path::new(line), &args, &mut stats);
                }
                Err(e) => eprintln!("Warning: failed to read a path from stdin: {e}"),
            }
        }
    } else if let Some(files) = files {
        for path in files {
            handle_file(&path, &args, &mut stats);
        }
    }

    ExitCode::from(finish(&args, &stats, started.elapsed().as_secs()) as u8)
}

fn warn_if_map_omits_video(args: &Args) {
    let Some(map) = &args.map else {
        return;
    };
    if map.contains(&0) {
        return;
    }

    let listed = map
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    eprintln!(
        "Warning: custom map '{listed}' does not contain index 0. Video streams typically start at index 0."
    );
}

fn handle_file(path: &Path, args: &Args, stats: &mut Stats) {
    let metadata = match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => {
            eprintln!("Error: not a file '{}'", path.display());
            return;
        }
        Err(e) => {
            eprintln!("Error: {e} '{}'", path.display());
            return;
        }
    };

    if !mkv::is_mkv(path) {
        eprintln!("Error: Not an mkv file. Skipping '{}'", path.display());
        return;
    }

    stats.processed += 1;

    if args.verify_only {
        if !args.skip_verify && !encode::verify(path, args.hwaccel) {
            stats.failed += 1;
        }
        return;
    }

    let config = match mkv::MkvConfig::new(path) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Error configuring file '{}': {e}", path.display());
            stats.failed += 1;
            if !args.dry_run {
                stats.input_bytes += metadata.len();
                add_output_len(&mkv::output_path(path), stats);
            }
            return;
        }
    };

    if args.dry_run {
        if let Err(e) = encode::run(&config, args) {
            eprintln!("Error encoding '{}': {e}", path.display());
            stats.failed += 1;
        }
        return;
    }

    stats.input_bytes += metadata.len();
    match encode::run(&config, args) {
        Ok(()) => {
            if !args.skip_verify && !encode::verify(&config.output, args.hwaccel) {
                stats.failed += 1;
            }
        }
        Err(e) => {
            eprintln!("Error encoding '{}': {e}", path.display());
            stats.failed += 1;
        }
    }
    add_output_len(&config.output, stats);
}

fn add_output_len(path: &Path, stats: &mut Stats) {
    if let Ok(metadata) = fs::metadata(path)
        && metadata.is_file()
    {
        stats.output_bytes += metadata.len();
    }
}

fn finish(args: &Args, stats: &Stats, elapsed_secs: u64) -> i32 {
    if args.verify_only {
        println!("Failed files: {} out of {}", stats.failed, stats.processed);
        return 0;
    }

    if args.dry_run {
        println!("Total files: {}", stats.processed);
        return if stats.failed > 0 { 1 } else { 0 };
    }

    let delta = nums::size_delta(stats.input_bytes, stats.output_bytes);
    let percent = nums::saved_percent(stats.input_bytes, delta);
    println!();
    println!("===================================");
    println!("Files processed : {}", stats.processed);
    println!("Failed files    : {}", stats.failed);
    println!(
        "Input size      : {}",
        nums::human_readable(stats.input_bytes)
    );
    println!(
        "Output size     : {}",
        nums::human_readable(stats.output_bytes)
    );
    println!(
        "Space saved     : {} ({percent}%)",
        nums::format_signed_size(delta)
    );
    println!("Elapsed time    : {}", nums::format_time(elapsed_secs));
    println!("===================================");

    if stats.failed > 0 { 1 } else { 0 }
}
