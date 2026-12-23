//! The file mirror of a rotary height (split from `params.rs`, **400-line files**).
//! Provenance: our own file format; no vendor material.

use serde::{Deserialize, Serialize};

/// A rotary height on the wire (#2774): a source word plus an offset in mm,
/// read as a radius about the fitted axis. Declared at v85; absent on every
/// older file, which runs the Z-plane law unchanged.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct RadialHeightDto {
    pub source: RadialSourceDto,
    #[serde(default)]
    pub offset: f64,
}

/// The source part of a [`RadialHeightDto`], serialized as a plain
/// snake_case string - the same discipline as `HeightRefDto`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RadialSourceDto {
    StockOd,
    ModelMaxRadius,
    Absolute,
}

impl From<crate::operation::RadialHeight> for RadialHeightDto {
    fn from(h: crate::operation::RadialHeight) -> Self {
        RadialHeightDto {
            source: h.source.into(),
            offset: h.offset,
        }
    }
}

impl From<RadialHeightDto> for crate::operation::RadialHeight {
    fn from(d: RadialHeightDto) -> Self {
        crate::operation::RadialHeight {
            source: d.source.into(),
            offset: d.offset,
        }
    }
}

impl From<crate::operation::RadialSource> for RadialSourceDto {
    fn from(s: crate::operation::RadialSource) -> Self {
        use crate::operation::RadialSource as R;
        match s {
            R::StockOd => RadialSourceDto::StockOd,
            R::ModelMaxRadius => RadialSourceDto::ModelMaxRadius,
            R::Absolute => RadialSourceDto::Absolute,
        }
    }
}

impl From<RadialSourceDto> for crate::operation::RadialSource {
    fn from(s: RadialSourceDto) -> Self {
        match s {
            RadialSourceDto::StockOd => crate::operation::RadialSource::StockOd,
            RadialSourceDto::ModelMaxRadius => crate::operation::RadialSource::ModelMaxRadius,
            RadialSourceDto::Absolute => crate::operation::RadialSource::Absolute,
        }
    }
}
