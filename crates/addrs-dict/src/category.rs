//! The dictionary categories: libpostal's dictionary file names.

use std::fmt;
use std::str::FromStr;

/// Declares [`Category`], with each variant next to its name.
macro_rules! categories {
    ($($variant:ident => $name:literal,)*) => {
        /// What a dictionary file lists. Variants are in the order of the
        /// spec's table, which is also the order of [`Category::ALL`] and of
        /// `Ord`. More may be added.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[non_exhaustive]
        pub enum Category {
            $($variant,)*
        }

        impl Category {
            /// Every category, in the order of the spec's table.
            pub const ALL: &[Category] = &[$(Category::$variant,)*];

            /// The category's name, which is its file name without `.toml`.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Category::$variant => $name,)*
                }
            }
        }
    };
}

categories! {
    StreetTypes => "street_types",
    StreetNames => "street_names",
    ConcatenatedSuffixesSeparable => "concatenated_suffixes_separable",
    ConcatenatedSuffixesInseparable => "concatenated_suffixes_inseparable",
    ConcatenatedPrefixesSeparable => "concatenated_prefixes_separable",
    CrossStreets => "cross_streets",
    Directionals => "directionals",
    Near => "near",
    Elisions => "elisions",
    Number => "number",
    HouseNumbers => "house_numbers",
    NoNumber => "no_number",
    PostOffice => "post_office",
    Postcodes => "postcodes",
    UnitTypesNumbered => "unit_types_numbered",
    UnitTypesStandalone => "unit_types_standalone",
    UnitDirections => "unit_directions",
    LevelTypesNumbered => "level_types_numbered",
    LevelTypesStandalone => "level_types_standalone",
    LevelTypesBasement => "level_types_basement",
    LevelTypesSubBasement => "level_types_sub_basement",
    LevelTypesMezzanine => "level_types_mezzanine",
    Staircases => "staircases",
    Entrances => "entrances",
    BuildingTypes => "building_types",
    PlaceNames => "place_names",
    Qualifiers => "qualifiers",
    Toponyms => "toponyms",
    Chains => "chains",
    CompanyTypes => "company_types",
    PersonalTitles => "personal_titles",
    PersonalSuffixes => "personal_suffixes",
    AcademicDegrees => "academic_degrees",
    GivenNames => "given_names",
    Surnames => "surnames",
    People => "people",
    Stopwords => "stopwords",
    Synonyms => "synonyms",
    Nulls => "nulls",
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A name that is not one of the categories.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown category {0:?}")]
pub struct UnknownCategory(pub String);

impl FromStr for Category {
    type Err = UnknownCategory;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Category::ALL
            .iter()
            .copied()
            .find(|category| category.as_str() == name)
            .ok_or_else(|| UnknownCategory(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        assert_eq!(Category::ALL.len(), 39);
        for &category in Category::ALL {
            assert_eq!(category.as_str().parse(), Ok(category));
            assert_eq!(category.to_string(), category.as_str());
        }
        assert_eq!(
            "ambiguous_expansions".parse::<Category>(),
            Err(UnknownCategory("ambiguous_expansions".to_owned()))
        );
    }
}
