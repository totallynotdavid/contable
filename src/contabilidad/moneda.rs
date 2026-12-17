use std::error::Error;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum MonedaAsiento {
    Nacional,
    Dolar,
}

impl MonedaAsiento {
    pub(crate) fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        Self::from_code(value).ok_or_else(|| "source currency must be MN or US".into())
    }

    pub(crate) fn from_code(value: &str) -> Option<Self> {
        match value {
            "MN" => Some(Self::Nacional),
            "US" => Some(Self::Dolar),
            _ => None,
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Nacional => "MN",
            Self::Dolar => "US",
        }
    }
}
