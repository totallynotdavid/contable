use std::collections::HashSet;

#[test]
fn sql_coverage_has_one_row_per_legacy_module_and_matching_summary_count() {
    let mut reader =
        csv::Reader::from_reader(include_bytes!("../docs/sql-coverage.csv").as_slice());
    let mut modules = HashSet::new();
    for row in reader.records() {
        let row = row.unwrap();
        let module = row.get(0).unwrap();
        assert!(
            modules.insert(module.to_owned()),
            "duplicate SQL coverage row for {module}"
        );
    }

    let summary = include_str!("../docs/sql-coverage.md");
    assert!(
        summary.contains(&format!("contains {} unique module IDs", modules.len())),
        "SQL coverage summary does not match the deduplicated index"
    );
}
