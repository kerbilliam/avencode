use std::fs::File;
use std::io::Read;
use std::path::Path;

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