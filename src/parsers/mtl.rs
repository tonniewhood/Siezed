use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use thiserror;

#[derive(thiserror::Error, Debug)]
pub enum MtlError {
    #[error(transparent)]
    IoError(io::Error),
}

pub fn parse_mtl(filename: &str) -> Result<(), MtlError> {
    let filepath = Path::new(filename);
    let mtl_file = match File::open(filepath) {
        Ok(f) => f,
        Err(e) => return Err(MtlError::IoError(e)),
    };
    let reader = BufReader::new(mtl_file);
    for line_result in reader.lines() {
        let line = match line_result {
            Ok(l) => l,
            Err(e) => return Err(MtlError::IoError(e)),
        };

        println!("{line}");
    }

    Ok(())
}
