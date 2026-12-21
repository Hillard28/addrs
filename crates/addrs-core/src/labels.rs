//! The output labels: libpostal's 20 labels, as a versioned label set.

use std::fmt;
use std::str::FromStr;

/// Version of the label set [`Label`] describes. A new label means a new
/// version.
pub const LABEL_SET: u32 = 1;

/// One output label. Variants are in libpostal's order, which is also the
/// order of [`Label::ALL`] and of `Ord`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Label {
    House,
    Category,
    Near,
    HouseNumber,
    Road,
    Unit,
    Level,
    Staircase,
    Entrance,
    PoBox,
    Postcode,
    Suburb,
    CityDistrict,
    City,
    Island,
    StateDistrict,
    State,
    CountryRegion,
    Country,
    WorldRegion,
}

impl Label {
    /// Every label, in libpostal's order.
    pub const ALL: [Label; 20] = [
        Label::House,
        Label::Category,
        Label::Near,
        Label::HouseNumber,
        Label::Road,
        Label::Unit,
        Label::Level,
        Label::Staircase,
        Label::Entrance,
        Label::PoBox,
        Label::Postcode,
        Label::Suburb,
        Label::CityDistrict,
        Label::City,
        Label::Island,
        Label::StateDistrict,
        Label::State,
        Label::CountryRegion,
        Label::Country,
        Label::WorldRegion,
    ];

    /// The label's name, as libpostal writes it (`house_number`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Label::House => "house",
            Label::Category => "category",
            Label::Near => "near",
            Label::HouseNumber => "house_number",
            Label::Road => "road",
            Label::Unit => "unit",
            Label::Level => "level",
            Label::Staircase => "staircase",
            Label::Entrance => "entrance",
            Label::PoBox => "po_box",
            Label::Postcode => "postcode",
            Label::Suburb => "suburb",
            Label::CityDistrict => "city_district",
            Label::City => "city",
            Label::Island => "island",
            Label::StateDistrict => "state_district",
            Label::State => "state",
            Label::CountryRegion => "country_region",
            Label::Country => "country",
            Label::WorldRegion => "world_region",
        }
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A name that is not one of the labels.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown label {0:?}")]
pub struct UnknownLabel(pub String);

impl FromStr for Label {
    type Err = UnknownLabel;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Label::ALL
            .into_iter()
            .find(|label| label.as_str() == name)
            .ok_or_else(|| UnknownLabel(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_in_declaration_order() {
        let mut sorted = Label::ALL;
        sorted.sort();
        assert_eq!(sorted, Label::ALL);
    }

    #[test]
    fn names_round_trip() {
        for label in Label::ALL {
            assert_eq!(label.as_str().parse::<Label>(), Ok(label));
            assert_eq!(label.to_string(), label.as_str());
        }
        assert_eq!(
            "House_number".parse::<Label>(),
            Err(UnknownLabel("House_number".to_owned()))
        );
    }

    #[test]
    fn libpostal_order() {
        let names: Vec<_> = Label::ALL.iter().map(|l| l.as_str()).collect();
        assert_eq!(
            names.join(","),
            "house,category,near,house_number,road,unit,level,staircase,entrance,po_box,\
             postcode,suburb,city_district,city,island,state_district,state,country_region,\
             country,world_region"
        );
    }
}
