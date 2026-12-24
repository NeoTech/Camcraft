//! The icon appearance preference and its disk words (#6646).
//! Provenance: CamCraft's own display preference; no third-party implementation.

/// The raster variant the CamCraft icon renderer uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconAppearance {
    #[default]
    Colour,
    Monochrome,
}

impl IconAppearance {
    pub const ALL: [Self; 2] = [Self::Colour, Self::Monochrome];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Colour => "Colour",
            Self::Monochrome => "Monochrome",
        }
    }

    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::Monochrome => "monochrome",
        }
    }

    pub(crate) fn disk_word(self) -> Option<&'static str> {
        (self == Self::Monochrome).then(|| self.word())
    }

    pub(crate) fn from_disk(word: Option<&str>, notes: &mut Vec<String>) -> Self {
        match word {
            None => Self::Colour,
            Some(word) => match Self::ALL.into_iter().find(|appearance| appearance.word() == word) {
                Some(appearance) => appearance,
                None => {
                    notes.push(format!("icon appearance '{word}' is not known - using colour"));
                    Self::Colour
                }
            },
        }
    }
}
