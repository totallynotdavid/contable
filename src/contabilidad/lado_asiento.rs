#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LadoAsiento {
    Debe,
    Haber,
}

impl LadoAsiento {
    pub(crate) fn from_detail_code(value: &str) -> Option<Self> {
        match value {
            "D" | "+" => Some(Self::Debe),
            "H" | "-" => Some(Self::Haber),
            _ => None,
        }
    }

    pub(crate) fn from_journal_code(value: &str) -> Option<Self> {
        match value {
            "D" => Some(Self::Debe),
            "H" => Some(Self::Haber),
            _ => None,
        }
    }

    pub(crate) fn is_debit(self) -> bool {
        matches!(self, Self::Debe)
    }

    pub(crate) fn opposite(self) -> Self {
        match self {
            Self::Debe => Self::Haber,
            Self::Haber => Self::Debe,
        }
    }

    pub(crate) fn code_like(self, example: &str) -> Option<&'static str> {
        match (self, example) {
            (Self::Debe, "D" | "H") => Some("D"),
            (Self::Haber, "D" | "H") => Some("H"),
            (Self::Debe, "+" | "-") => Some("+"),
            (Self::Haber, "+" | "-") => Some("-"),
            _ => None,
        }
    }

    pub(crate) fn total_mut(self, totals: &mut (i128, i128)) -> &mut i128 {
        match self {
            Self::Debe => &mut totals.0,
            Self::Haber => &mut totals.1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LadoAsiento;

    #[test]
    fn parses_legacy_detail_aliases_and_strict_journal_codes() {
        for (code, side) in [
            ("D", LadoAsiento::Debe),
            ("+", LadoAsiento::Debe),
            ("H", LadoAsiento::Haber),
            ("-", LadoAsiento::Haber),
        ] {
            assert_eq!(LadoAsiento::from_detail_code(code), Some(side));
        }

        assert_eq!(LadoAsiento::from_journal_code("D"), Some(LadoAsiento::Debe));
        assert_eq!(
            LadoAsiento::from_journal_code("H"),
            Some(LadoAsiento::Haber)
        );
        assert_eq!(LadoAsiento::from_journal_code("+"), None);
        assert_eq!(LadoAsiento::from_journal_code("-"), None);
        assert_eq!(LadoAsiento::from_detail_code("X"), None);
    }

    #[test]
    fn destination_codes_preserve_the_source_notation() {
        for (source, debit, credit) in [
            ("D", "D", "H"),
            ("H", "H", "D"),
            ("+", "+", "-"),
            ("-", "-", "+"),
        ] {
            let side = LadoAsiento::from_detail_code(source).unwrap();
            assert_eq!(side.code_like(source), Some(debit));
            assert_eq!(side.opposite().code_like(source), Some(credit));
        }
    }
}
