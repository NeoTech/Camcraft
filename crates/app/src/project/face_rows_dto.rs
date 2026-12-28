//! The Face row direction of a project file (#7910): `along_x` is the
//! default and absent from the file, so every earlier save stays
//! byte-identical and keeps its rows; a new Face writes `auto`. An older
//! build reads the file without the key.
//! Provenance: our own file format; no vendor material.

use serde::{Deserialize, Serialize};

use crate::machining2d::FaceRows;

/// Which way a Face's rows run.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FaceRowsDto {
    #[default]
    AlongX,
    AlongY,
    Auto,
}

impl FaceRowsDto {
    pub(super) fn is_default(&self) -> bool {
        *self == FaceRowsDto::AlongX
    }
}

impl From<FaceRows> for FaceRowsDto {
    fn from(r: FaceRows) -> Self {
        match r {
            FaceRows::AlongX => FaceRowsDto::AlongX,
            FaceRows::AlongY => FaceRowsDto::AlongY,
            FaceRows::Auto => FaceRowsDto::Auto,
        }
    }
}

impl From<FaceRowsDto> for FaceRows {
    fn from(r: FaceRowsDto) -> Self {
        match r {
            FaceRowsDto::AlongX => FaceRows::AlongX,
            FaceRowsDto::AlongY => FaceRows::AlongY,
            FaceRowsDto::Auto => FaceRows::Auto,
        }
    }
}
