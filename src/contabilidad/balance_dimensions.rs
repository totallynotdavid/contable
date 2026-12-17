use std::error::Error;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum BalanceLevel {
    Unspecified,
    Account,
    Annex,
    Document,
}

impl BalanceLevel {
    pub(crate) fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "" => Ok(Self::Unspecified),
            "1" => Ok(Self::Account),
            "2" => Ok(Self::Annex),
            "3" => Ok(Self::Document),
            _ => Err(format!("unsupported balance level {value}").into()),
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Unspecified => "",
            Self::Account => "1",
            Self::Annex => "2",
            Self::Document => "3",
        }
    }

    pub(crate) fn includes_annex(self) -> bool {
        matches!(self, Self::Annex | Self::Document)
    }

    pub(crate) fn includes_document(self) -> bool {
        matches!(self, Self::Document)
    }
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct BalanceDimensions {
    pub(crate) annex: String,
    pub(crate) reference_annex: String,
    pub(crate) document_type: String,
    pub(crate) document_number: String,
    pub(crate) document_date: String,
    pub(crate) due_date: String,
    pub(crate) reference_2_type: String,
    pub(crate) reference_2_number: String,
    pub(crate) reference_2_date: String,
}

pub(crate) struct BalanceDimensionColumns {
    annex: Option<usize>,
    reference_annex: Option<usize>,
    document_type: Option<usize>,
    document_number: Option<usize>,
    document_date: Option<usize>,
    due_date: Option<usize>,
    reference_2_type: Option<usize>,
    reference_2_number: Option<usize>,
    reference_2_date: Option<usize>,
}

impl BalanceDimensionColumns {
    pub(crate) fn from_headers(headers: &csv::StringRecord) -> Self {
        let find = |name| headers.iter().position(|header| header == name);
        Self {
            annex: find("annex"),
            reference_annex: find("reference_annex"),
            document_type: find("document_type"),
            document_number: find("document_number"),
            document_date: find("document_date"),
            due_date: find("due_date"),
            reference_2_type: find("document_reference_2_type"),
            reference_2_number: find("document_reference_2_number"),
            reference_2_date: find("document_reference_2_date"),
        }
    }

    pub(crate) fn for_level(
        &self,
        level: BalanceLevel,
        row: &csv::StringRecord,
    ) -> BalanceDimensions {
        let include_annex = level.includes_annex();
        let include_document = level.includes_document();
        BalanceDimensions {
            annex: if include_annex {
                field(row, self.annex)
            } else {
                String::new()
            },
            reference_annex: if include_document {
                field(row, self.reference_annex)
            } else {
                String::new()
            },
            document_type: if include_document {
                field(row, self.document_type)
            } else {
                String::new()
            },
            document_number: if include_document {
                field(row, self.document_number)
            } else {
                String::new()
            },
            document_date: if include_document {
                field(row, self.document_date)
            } else {
                String::new()
            },
            due_date: if include_document {
                field(row, self.due_date)
            } else {
                String::new()
            },
            reference_2_type: if include_document {
                field(row, self.reference_2_type)
            } else {
                String::new()
            },
            reference_2_number: if include_document {
                field(row, self.reference_2_number)
            } else {
                String::new()
            },
            reference_2_date: if include_document {
                field(row, self.reference_2_date)
            } else {
                String::new()
            },
        }
    }
}

fn field(row: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .and_then(|column| row.get(column))
        .unwrap_or_default()
        .to_owned()
}
