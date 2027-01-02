//! [`DeclarationFeature`]: a field or flag of the declaration tables that came after the first tables, and [`DeclarationFeatures`], the ones a module uses. The table
//! `[declaration_features]` of sdk/decl/version.toml names for each the first versions that take it, so that an older runtime or service refuses the file and says why.

use crate::sdkgen::declaration_feature_floor;

/// One row of `[declaration_features]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationFeature {
    /// A setting names its word.
    SettingWord,
    /// A list parameter offers options (`DK_OFFERED`).
    Offered,
    /// A list parameter has retired options (`DK_RETIRED`).
    Retired,
    /// A parameter depends on a list (`depends`).
    Depends,
    /// A parameter passes the level's knob by (`DK_PARAM_KEEPS_LEVEL`).
    KeepsLevel,
    /// A knob of an effect has steps, so its value is not smoothed (`DK_PARAM_STEPPED`).
    Stepped,
}

impl DeclarationFeature {
    pub const ALL: [DeclarationFeature; 6] = [
        Self::SettingWord,
        Self::Offered,
        Self::Retired,
        Self::Depends,
        Self::KeepsLevel,
        Self::Stepped,
    ];
}

/// The features that a module's tables use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeclarationFeatures(u8);

impl DeclarationFeatures {
    pub fn add(&mut self, feature: DeclarationFeature) {
        self.0 |= 1 << feature as u8;
    }

    fn iter(self) -> impl Iterator<Item = DeclarationFeature> {
        DeclarationFeature::ALL
            .into_iter()
            .filter(move |&f| self.0 & 1 << f as u8 != 0)
    }

    /// The least runtime that takes them all, packed (0: none used).
    pub fn runtime(self) -> u32 {
        self.iter()
            .map(|f| declaration_feature_floor(f).runtime)
            .max()
            .unwrap_or(0)
    }

    /// The least machines service that takes them all, packed (0: none of them is the service's).
    pub fn machines(self) -> u32 {
        self.iter()
            .map(|f| declaration_feature_floor(f).machines)
            .max()
            .unwrap_or(0)
    }

    /// The least fx service that takes them all, packed (0: none of them is the service's).
    pub fn fx(self) -> u32 {
        self.iter()
            .map(|f| declaration_feature_floor(f).fx)
            .max()
            .unwrap_or(0)
    }
}

impl FromIterator<DeclarationFeature> for DeclarationFeatures {
    fn from_iter<I: IntoIterator<Item = DeclarationFeature>>(features: I) -> Self {
        let mut all = Self::default();
        features.into_iter().for_each(|f| all.add(f));
        all
    }
}

#[cfg(test)]
mod tests;
