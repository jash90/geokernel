# Command matrix

`docs/command-matrix.csv` has one row per entry of GeoGebra's `Commands` enum
(`Commands.java`, with table ids from `CommandsConstants.java`), in enum order.
Do not edit it by hand; regenerate it:

    python3 -I tools/command-matrix/build_command_matrix.py \
        --source <geogebra checkout> --out docs/command-matrix.csv

`--check` exits non-zero when the file on disk differs from the generated one.
The script prints the counts it found (entries, aliases, rows per group,
status and priority, forms) so they can be compared with the project plan.
CI has no upstream checkout; there `crates/geo-golden/tests/command_forms.rs`
fails when the forms columns or the `done` status disagree with the two files
below. The script's own tests: `python3 -m unittest test_build_command_matrix`
in this directory.

## Columns

`command,alias_of,group,priority,status,forms_total,forms_done,notes`

- `alias_of`: empty for a real command; for an alias, the command it points to.
  Aliases are the `case` labels of `Commands.englishToInternal`; chains are
  followed to a real command. An alias inherits group, priority and status
  from its target. Deferred aliases also carry their target's phase-2 marker.
- `group`: the table constant without `TABLE_`, lower case (`geometry`, `3d`).
  The group `english` is the table of renamed commands that are not aliases;
  it has no topic, so those rows fall under the unclassified rule below.
- `forms_total`: the number of 2D forms of the command in `forms.csv`.
- `forms_done`: the number of those forms with a row in `form-evidence.toml`.
  Both are empty for aliases (they count under their target) and for rows
  out of scope.

## Forms and their evidence

`forms.csv` (`command,group,forms_2d,forms`) lists every 2D form of every
in-scope command as an argument signature: `point,point`, `()` for no
argument, and `...` repeating the token before it. A token is the kind
upstream's command processor tests for (`number`, `line`, `conic`, ...);
`any`, `path` and `region` are wildcards. The forms come from an inventory of
the command processors at upstream commit 112919f, with every alternative of
an argument (`polygon|polyline`) written as a form of its own; 3D forms are
left out. The file must list exactly the in-scope commands of the matrix.

`form-evidence.toml` has one row per done form. A row with `giac = true`
marks a form that agrees only with the kernel's optional `giac` feature
(docs/cas-giac.md): its cases are checked against
`crates/geo-golden/known-gaps-giac.toml`, every recorded case that calls the
form must agree there, and the command's notes in the matrix list such forms.
`forms_done` counts them; the script prints how many of the total they are. It can cite golden case ids
that call the command in that form, a disposition in `DIFFERENCES.md`, or
both. A difference reference uses `section-slug: Area text`. Its first cell
names the command with the form's tokens in backticks, such as
`` `Mod(function, function)` `` or `` `AxisStepX()` ``.
`crates/geo-golden/tests/command_forms.rs` checks that each cited case exists,
has no known gap, and calls the command by its name or an alias with matching
arguments. A recorded rejection can provide evidence for a refused form.
The test reads each argument's kind from the case's first snapshot
or the literal argument. A wildcard form requires
a disposition, with the exception of transformation forms whose cases cover
all supported core geometry kinds. Cases can document supported inputs
alongside a disposition.

A form needs agreement on every recorded line that may call it. If there
is a deterministic agreeing recording and a separate recording contains a
forced difference, list the latter's id in `forced_gaps`. The test verifies
that each listed case speaks against the form and has a reason starting
with `Forced:` in the relevant golden ledger. The lines that a mismatch
speaks against are the
lines that make a disagreeing object, and those that make an object they read
unless the recording compares that object and it agrees. A line
that moves an object and evaluates what depends on it (`Locus`, `Maximize`,
`Minimize`) speaks against everything it reads. A mismatch that names no
object speaks against the whole case. The replay stops at a refused script
line before it compares anything, so the test replays the case without that
line and the lines that read what it makes: they alone are spoken against when
everything else agrees, and the whole case is when it does not.

Here a call reaches a form the way upstream's command
processors would take it: a circle or a conic part reaches a `conic` token, a
segment or a ray a `line` token, an angle a `number` token, and an argument
whose kind cannot be told without the kernel (a nested call, a free
variable, an equation typed in place) reaches every token its shape allows.
A call that shows one form of the command exactly reaches only that form.
To list candidate cases for new rows:

    cargo test -p geo-golden --test command_forms -- --ignored --nocapture

## Status and priority rules

0. The commands in `OUT_OF_SCOPE_COMMANDS` (`var`, `cov`, `Polyhedron`,
   `CornerThreeD`, `Evaluate`, `Stadium`, `TableToChart`) `EXCLUDED_ALGEBRA` and `EXCLUDED_FUNCTION`
   have status `out_of_scope` and an empty priority, regardless of their group.
   The exclusion maps record the reason in the matrix's
   `notes` column. `forms.csv` contains the signatures of in-scope commands.
1. Groups `3d`, `spreadsheet`, `probability`, `cas`, `scripting`,
   `statistics`: status `out_of_scope`, priority empty.
   For `scripting`, `docs/script-commands.csv` states the scope and the status
   of each form until this rule drops the group.
2. Hand-listed exceptions the kernel already covers in part: `notes` lists
   the covered forms (the status comes from rule 5); an alias copies its target.
   The list lives in `PARTIAL` in the script and comes from
   `crates/geo-kernel/src/script.rs` and the group files in
   `crates/geo-kernel/src/algo/`. The priority is `P0` for the commands of
   the first kernel (`FIRST_KERNEL` in the script), otherwise the priority
   of the group. These win over rule 1.
3. Groups `geometry`, `conic`, `transformation`: status `todo`, priority `P1`.
4. Everything else: status `todo`, priority `P2`. This includes groups the
   script cannot place confidently (currently `english`); the script
   reports them.
5. The forms decide the status of every row in scope, after rules 2-4 set
   the priority and notes: `done` when the command has at least one form and
   every form is done, `partial` when some are, `todo` when none is. A
   command with no 2D form is never `done`. A hand-listed partial whose
   forms are not done yet (for example forms with a wildcard argument) is
   `todo`; its `notes` still list what the kernel covers.

The `Phase 2 (step N):` prefix in `notes` identifies deferred commands
in the [phase 2 register](../../docs/phase-2-register.md). The kernel
inventory also uses `out_of_scope` for script forms tracked in
`docs/script-commands.csv` and commands tied to UI selection state.
