# Working rules

- Port one legacy menu module or data-file workflow per change. Before coding,
  name its legacy ID, product/build and menu source, form, title, manual or
  recovered-source evidence, Rust module, inputs, outputs, and direct
  dependencies. A legacy ID alone does not identify a workflow; inspect the
  form and handler before reusing or aliasing an implementation. Keep the
  legacy name when the mapping is supported.
- When the recovered SQL menu, form caption or loader, and manual disagree on
  a module's name or behavior, treat the mapping as unresolved. Record the
  conflicting evidence and anchors in SQL coverage; implement only behavior
  supported by the handler, and keep parity partial until the mapping is
  resolved.
- Trace every legacy table opened, key selected, and field written before
  mapping a screen to an existing workflow. A matching title can hide a
  separate catalog, join key, or deletion rule.
- Scope voucher identity to the accounting-year boundary. Within one year, a
  subjournal/voucher pair must have one date. A report that combines years
  matches by date, subjournal, and voucher so the number can restart in another
  year. Keep annual journal import and translation contracts at their existing
  scope; do not broaden them to match a report's multi-year input. Test reuse
  across years and conflicting dates within one year through each affected
  public route.
- Check legacy table field widths and populated values before applying narrower
  CSV key limits. If a manual and a later table or form disagree, record the
  build-specific evidence and keep the affected parity claim partial.
- Trace the manual, recovered handlers, and callers separately. Do not infer
  missing calculations, filters, ordering, or persistence. Record the exact
  gap and keep parity partial until populated legacy results support a match.
- Fail closed when required legacy meaning is unresolved. A missing required
  mapping, join row, or persisted selector must return a clear error; do not
  replace it with a blank label, zero, arbitrary match, or derived value that
  looks valid. When the supported portion is still useful, show a visible
  partial-parity notice and record the exact gap.
- Treat recovered form defaults as part of the public route contract. Record
  each selector's default, supported explicit options, and unknown values from
  the exact form/build. Test an omitted default and each supported explicit
  override through the exact legacy-named CLI route, and assert output values.
  Do not infer defaults or dynamic selector choices from a neighboring module.
- Derive expected report values from the test fixture and accounting rules.
  Do not use another native route's output as the only oracle for a new route;
  routes sharing an implementation can share the same defect. Cross-route
  equality may supplement explicit expected fields and amounts.
- In Typst, use tuples for table columns, alignments, headers, and cells;
  square brackets create content blocks. Build conditional columns and cells
  by tuple concatenation, then compile and inspect every supported layout.
- Keep conditional Typst schemas and row cells the same width. A report's
  optional headers, alignments, columns, and row values must be built from the
  same selection, and each supported variant must compile and render values.
- Integrate a workflow's module export, public CLI route, usage, workflow docs,
  and SQL coverage row together. Test through the real CLI or import path and
  assert output plus source and target file effects. For query docs, trace each
  reported field to the command's actual query or join; name a separate command
  when related-table details are fetched elsewhere. Test the exact emitted
  fields and values. For a legacy-named SQL route, call that exact name in the
  test; testing only the shared workflow does not cover route registration.
  Audit route coverage by reading command arguments in test bodies; one test
  file can cover several legacy names.
  Treat each CSV input and output as its own schema, name column indexes by
  schema, and assert emitted field values, not only row counts. Never pass one
  CSV path to consumers that require different headers; expose separately named
  inputs, or normalize at an explicit boundary and test that conversion through
  the public route.
  Journal-derived reports validate the complete journal
  and chart before applying report filters. Include an invalid voucher outside
  the selected account or date range in the public CLI regression and assert
  that the command fails without publishing a report.
- Give parallel tests unique temporary paths. Build each path from a process ID
  and an atomic per-process counter, create it atomically, and retry on
  `AlreadyExists`; timestamps alone can collide across test processes. Do not
  share a hard-coded scratch directory or output filename between tests.
- Read every caller before changing a shared producer or import contract. Keep
  existing callers working and exercise each affected public workflow.
- Mark review workpapers as partial when parity is unverified. Keep fixed
  machine-import formats unchanged and document their parity limits alongside
  the workflow.
- A successful Typst compile proves only that the report builds. New or
  modified PDF report regressions must extract and assert rendered text for
  selected values, ordering, and the visible partial-parity notice when
  applicable. Claim legacy
  page or layout parity only after comparing a populated legacy report. Typst
  and PDF text extraction are required test tools; a missing tool is a test
  setup failure and must not silently skip the regression.
- Keep one SQL coverage row per unique module ID. Combine workflows that share
  a module ID, then recompute the menu-match and unassessed counts from the
  deduplicated inventory. Keep menu presence, implemented routes, and verified
  legacy parity as separate states.

See [the workflow manual](docs/workflows.md),
[SQL coverage](docs/sql-coverage.md), and the existing module docs for input
formats and behavior.
