//! Sectors an investor would name, from the industry codes of Norway (SN 2025) and Sweden (SNI 2025). Their first four
//! digits are those of NACE 2.1.

use serde::{Deserialize, Serialize};

macro_rules! sectors {
    ($($name:ident => $label:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Sector { $($name),* }

        impl Sector {
            pub const ALL: &[Sector] = &[$(Sector::$name),*];

            pub fn label(self) -> &'static str {
                match self { $(Sector::$name => $label),* }
            }
        }
    };
}

sectors! {
    Seafood => "Farming and seafood",
    OilAndMining => "Oil, gas and mining",
    Food => "Food and drink",
    ConsumerGoods => "Consumer goods",
    Materials => "Materials and metal",
    Machinery => "Machinery and electronics",
    EnergyAndWaste => "Energy, water and waste",
    Construction => "Construction",
    BuildingServices => "Building installation and trades",
    Wholesale => "Wholesale",
    Retail => "Retail",
    Transport => "Transport and logistics",
    Hospitality => "Hotels and restaurants",
    Software => "Software and IT",
    Media => "Media",
    Finance => "Finance and insurance",
    RealEstate => "Real estate",
    ProfessionalServices => "Professional services",
    BusinessServices => "Business services",
    Education => "Education and childcare",
    Health => "Health and care",
    Leisure => "Sports, culture and leisure",
    Repair => "Repair and personal services",
}

impl Sector {
    pub fn of(industry: &str) -> Self {
        let division: u32 = industry.get(..2).and_then(|d| d.parse().ok()).unwrap_or(0);
        match division {
            1..=3 => Self::Seafood,
            5..=9 => Self::OilAndMining,
            10..=12 => Self::Food,
            13..=18 | 31 | 32 => Self::ConsumerGoods,
            19..=25 => Self::Materials,
            26..=30 | 33 => Self::Machinery,
            35..=39 => Self::EnergyAndWaste,
            41 | 42 => Self::Construction,
            43 => Self::BuildingServices,
            46 => Self::Wholesale,
            47 => Self::Retail,
            49..=53 => Self::Transport,
            55 | 56 => Self::Hospitality,
            58 if industry.starts_with("58.2") => Self::Software,
            58..=60 => Self::Media,
            61..=63 => Self::Software,
            64..=66 => Self::Finance,
            68 => Self::RealEstate,
            69..=74 => Self::ProfessionalServices,
            77..=82 => Self::BusinessServices,
            85 => Self::Education,
            75 | 86..=88 => Self::Health,
            90..=93 => Self::Leisure,
            _ => Self::Repair,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_software_from_other_publishing() {
        assert_eq!(Sector::of("58.290"), Sector::Software);
        assert_eq!(Sector::of("58.110"), Sector::Media);
        assert_eq!(Sector::of("43.221"), Sector::BuildingServices);
    }
}
