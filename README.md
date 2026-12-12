# avencode

`avencode` re-encodes `.mkv` files to 10-bit AV1 with `libsvtav1`, converts selected lossless audio tracks to FLAC, and checks the result by decoding it. The program runs on Windows and Linux.

`avencode.ps1` is the original script. This document describes the Rust program.

## Features

* **AV1 encoding.** Video streams are encoded with `libsvtav1` as `yuv420p10le`. Other video, audio, and subtitle streams in the file are mapped in order. Stream types outside those three are left out. Attachments are mapped with `-map 0:t?`.
* **Deinterlacing.** Each mapped video stream's `field_order` is read from ffprobe. Interlaced orders (`tt`, `bb`, `tb`, `bt`) are deinterlaced with `bwdif` in `send_field` mode, which emits one frame per field. Progressive, unknown, and missing orders are encoded without a deinterlace filter. `--progressive` treats every input as progressive and skips the filter. `--deinterlace` and `--diframe-preserve` apply a filter to every file.
* **Lossless audio to FLAC.** TrueHD, PCM (`pcm_s16le`, `pcm_s24le`, `pcm_s16be`, `pcm_s24be`, `pcm_bluray`), and DTS are eligible. DTS is converted only when its profile is exactly `DTS-HD MA`. Other audio, including DTS:X, is copied. Subtitles are copied.
* **Keyframes on chapters.** ffmpeg is told to force a keyframe at each chapter. `--no-force-keyframes` turns that off. Chapters are copied unless `--start` or `--stop` is set, in which case they are dropped.
* **Verification.** After a successful encode, the output is decoded to `null`. An empty decode log is removed. A log with errors is kept beside the file as `FILE_errors.log`.
* **One file at a time.** Paths are read from the command line or from standard input and processed as they arrive. The summary keeps running totals for the file count, failures, and byte sizes.

## Prerequisites

* `ffmpeg` and `ffprobe` on `PATH`
* A Rust toolchain if you are building it yourself

```bash
cargo build --release
```

The binary is `target/release/avencode` (`avencode.exe` on Windows).

## Paths and encoding

Pass file paths as arguments, or send one path per line on standard input. The program does not expand wildcards. The shell does that before `avencode` starts, so quote a name when you want it taken literally:

```bash
avencode "Show A [Part 1].mkv"
```

A path with a `.mkv` extension is accepted in any ASCII case. A file with no extension is accepted when its first four bytes are the Matroska header. Output is written next to the input as `name-reenc.mkv`, so `映画.mkv` becomes `映画-reenc.mkv`.

Arguments are Unicode. Japanese and other non-ASCII names work on Windows and Linux, including from Windows PowerShell 5.1, because the command line itself is Unicode.

Standard input is different. Each line is decoded as UTF-8. A UTF-8 list works on Linux and in PowerShell 7:

```bash
avencode < vids.txt
```

```powershell
Get-Content -Encoding utf8 vids.txt | avencode
```

Shift-JIS (CP932) text is not decoded. A line that is not valid UTF-8 is skipped with a warning.

Windows PowerShell 5.1 writes a pipeline to a native program as UTF-16. `Get-Content vids.txt | avencode` from Windows PowerShell 5 does not work, including for Japanese names. Use PowerShell 7, or pass the paths as arguments.

If standard input is a terminal, the program waits for file arguments. Pass `-` to read standard input anyway. When `-` is present, other file arguments are ignored and the path list comes only from standard input.

An output that already exists is left in place. That file counts as failed. ffmpeg is not given permission to overwrite it.

## Options

| Option | Default | Description |
| --- | --- | --- |
| `files` | | `.mkv` files. `-` reads paths from standard input. |
| `--crf` | `18` | Constant rate factor passed to `libsvtav1`. |
| `--preset` | `4` | SVT-AV1 preset passed through to ffmpeg. |
| `--vboost` | `2` | `variance-boost-strength`. |
| `--sfilm-grain` | `0` | Synthetic film grain. `0` leaves it off. |
| `--denoise` | `0` | `film-grain-denoise`, used only when film grain is on. |
| `--map` | all handled streams | Comma-separated input stream indexes to keep, such as `--map 0,1,2`. |
| `--start` | | Trim start, in ffmpeg's time format. Drops chapters. |
| `--stop` | | Trim end, in ffmpeg's time format. Drops chapters. |
| `--deinterlace` | off | Force `bwdif` in `send_field` mode on every file, including progressive video. |
| `--diframe-preserve` | off | Force `bwdif` in `send_frame` mode on every file. This wins when both deinterlace flags are set. |
| `--progressive` | off | Treat every input as progressive and do not deinterlace. Cannot be combined with `--deinterlace` or `--diframe-preserve`. |
| `--no-force-keyframes` | off | Do not force keyframes at chapter markers. |
| `--hwaccel` | off | During verification, pass `-hwaccel auto` to ffmpeg. |
| `--verify-only` | off | Do not encode. Decode each input and print the failure count. Exits `0`. |
| `--skip-verify` | off | Encode without decoding the output afterward. |
| `-d`, `--dry-run` | off | Print each ffmpeg command and the file count. Nothing is encoded. |

By default, a file is deinterlaced when any mapped video stream has an interlaced `field_order`. The filter is `bwdif=mode=send_field`. avencode prints the field order before it encodes that file. One interlaced stream deinterlaces the file's video, because the filter is applied to every video stream. `--progressive` turns the check off for the whole batch. `--deinterlace` and `--diframe-preserve` deinterlace even when the file is progressive.

`--map` that does not include index `0` prints a warning and continues. Video usually starts at index 0.

`--dry-run` exits `1` when a file cannot be probed. A normal encode exits `1` when any file fails. `--verify-only` exits `0`.

A finished encode prints the number of files, failures, input size, output size, space saved, and elapsed time. Sizes use binary units (`KiB`, `MiB`, and so on). When the outputs are larger than the inputs, the saved amount is negative.

## Examples

Encode one file:

```bash
avencode "C:\Media\Movie.mkv"
```

Choose a preset and CRF:

```bash
avencode --preset 5 --crf 20 movie.mkv
```

Keep the first two streams and add film grain:

```bash
avencode --map 0,1 --sfilm-grain 8 --denoise 1 input.mkv
```

Preview the ffmpeg command:

```bash
avencode --dry-run test.mkv
```

Encode a UTF-8 path list:

```bash
avencode --preset 5 --crf 20 < vids.txt
```

```powershell
Get-Content -Encoding utf8 vids.txt | avencode --preset 5 --crf 20
```

Verify existing files without encoding:

```bash
avencode --verify-only movie-reenc.mkv
```
