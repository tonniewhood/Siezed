use std::{fs::File, io::BufReader, path::Path};

use crate::scene::Scene;

#[derive(thiserror::Error, Debug)]
pub enum SceneError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    JSONError(#[from] serde_json::Error),
}

pub fn from_json(json_filepath: &str) -> Result<Scene, SceneError> {
    let file = File::open(Path::new(json_filepath))?;
    let reader = BufReader::new(file);

    let scene: Scene = serde_json::from_reader(reader)?;
    Ok(scene)
}
