// Follows GeoGebra's EUPL 1.2 CopyPasteCut and RelativeCopy.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! What the clipboard of the spreadsheet keeps of a copied cell.
//!
//! `CopyPasteCut.cellBufferGeo` holds the copied objects themselves, so a
//! cell that was deleted or defined anew after the copy is pasted with the
//! definition it had (`spreadsheet-equationcopy`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use super::equations::definition_line;
use super::{moved_source, Address, Copied, Reference, LIMIT, MAX_SOURCE_BYTES};
use crate::{expr, Construction, Id, Kind};

/// The most text that the definitions behind a copied block take, and that
/// the formulas of one paste take when they hold definitions of deleted
/// cells: as much as a pasted text.
const MAX_COPIED_BYTES: usize = 1 << 20;

/// A block of copied cells.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CopiedCells {
    cells: Vec<CopiedCell>,
    /// What defines the objects the formulas read, by themselves and through
    /// others.
    read: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
struct CopiedCell {
    kind: Kind,
    /// Whether it read nothing.
    free: bool,
    source: Option<(String, Copied)>,
}

impl CopiedCell {
    fn formula(&self) -> Option<&str> {
        match &self.source {
            Some((formula, Copied::Formula | Copied::Equation)) => Some(formula),
            _ => None,
        }
    }
}

impl Construction {
    /// The cells `ids` as the clipboard keeps them.
    pub fn copied_cells(&self, ids: impl IntoIterator<Item = Id>) -> CopiedCells {
        let cells: Vec<CopiedCell> = ids
            .into_iter()
            .map(|id| CopiedCell {
                kind: self.kind(id),
                free: self.is_free_copy(id),
                source: self.copy_source(id),
            })
            .collect();
        let read = self.read_definitions(cells.iter().filter_map(CopiedCell::formula));
        CopiedCells { cells, read }
    }

    /// What defines the objects that the formulas read, each object once,
    /// the nearest ones first when there are too many.
    fn read_definitions<'a>(
        &self,
        formulas: impl Iterator<Item = &'a str>,
    ) -> BTreeMap<String, String> {
        let mut read = BTreeMap::new();
        let mut seen = HashSet::new();
        let mut pending = VecDeque::new();
        let mut bytes = MAX_COPIED_BYTES;
        for formula in formulas {
            let names = read_names(formula).into_iter();
            pending.extend(names.filter(|name| seen.insert(name.clone())));
        }
        while let Some(name) = pending.pop_front() {
            let Some(source) = self.id(&name).and_then(|id| self.read_source(id)) else {
                continue;
            };
            let Some(left) = bytes.checked_sub(name.len() + source.len()) else {
                break;
            };
            bytes = left;
            let names = read_names(&source).into_iter();
            pending.extend(names.filter(|name| seen.insert(name.clone())));
            read.insert(name, source);
        }
        read
    }

    /// What a formula shows for the object `id` once it is deleted: its
    /// definition, a negative number in brackets.
    fn read_source(&self, id: Id) -> Option<String> {
        if self.is_blank_cell(id) {
            return None;
        }
        let typed = self.construction_source(id).filter(|source| {
            // A free number that was set later keeps no definition.
            !self.def(id).is_free() || self.numeric_value(source) == self.number(id)
        });
        let source = match typed {
            Some(source) => source.to_owned(),
            None => self.copy_source(id)?.0,
        };
        Some(if source.starts_with('-') && self.def(id).is_free() {
            format!("({source})")
        } else {
            source
        })
    }

    fn is_free_copy(&self, id: Id) -> bool {
        self.def(id).is_free() || self.is_independent_text(id) || self.is_independent_equation(id)
    }

    /// The lines that paste the cells.
    pub fn paste<'a>(&'a self, copied: &'a CopiedCells) -> Paste<'a> {
        let names = copied.read.keys().map(String::as_str);
        let deleted: HashSet<&str> = names.filter(|name| self.id(name).is_none()).collect();
        // The names that read a deleted one, by themselves or through others.
        let mut readers: HashMap<String, Vec<&str>> = HashMap::new();
        if !deleted.is_empty() {
            for (name, source) in &copied.read {
                for read in read_names(source) {
                    readers.entry(read).or_default().push(name);
                }
            }
        }
        let mut lost = BTreeSet::new();
        let mut pending: Vec<&str> = deleted.iter().copied().collect();
        while let Some(name) = pending.pop() {
            if lost.insert(name) {
                pending.extend(readers.get(name).into_iter().flatten());
            }
        }
        Paste {
            c: self,
            copied,
            deleted,
            lost,
            written: HashMap::new(),
            bytes: MAX_COPIED_BYTES,
        }
    }
}

/// A paste of copied cells.
pub struct Paste<'a> {
    c: &'a Construction,
    copied: &'a CopiedCells,
    /// The names of the copied definitions that no object has by now.
    deleted: HashSet<&'a str>,
    /// Those and every name that reads one of them.
    lost: BTreeSet<&'a str>,
    /// What stands for a deleted name in a text (`true`) and in any other
    /// formula, `None` when it gets too long.
    written: HashMap<(bool, &'a str), Option<String>>,
    bytes: usize,
}

impl<'a> Paste<'a> {
    /// The line that pastes the cell `index` of the block, copied at `from`,
    /// into the cell `to`. `None` when it has no definition to copy.
    pub fn line(
        &mut self,
        index: usize,
        from: Address,
        to: Address,
    ) -> Result<Option<String>, String> {
        let cell = &self.copied.cells[index];
        let columns = i32::from(to.column) - i32::from(from.column);
        let rows = i32::from(to.row) - i32::from(from.row);
        let source = match self.current(index, from) {
            Some(id) => self.c.copy_source(id),
            None => cell.source.clone(),
        };
        let Some((mut source, copied)) = source else {
            return Ok(None);
        };
        if copied != Copied::Value {
            if !self.deleted.is_empty() {
                let Some(written) = self.without_deleted(&source, cell.kind == Kind::Text) else {
                    return Ok(None);
                };
                if written != source {
                    self.bytes = self.bytes.checked_sub(written.len()).ok_or(LIMIT)?;
                }
                source = written;
            }
            let Ok(moved) = moved_source(&source, columns, rows) else {
                return Ok(None);
            };
            source = moved;
        }
        let equation = copied == Copied::Equation;
        Ok(Some(definition_line(&to.label(), &source, equation)))
    }

    /// The object in the cell `from` when it still is the one that was
    /// copied there as the cell `index` of the block.
    pub fn current(&self, index: usize, from: Address) -> Option<Id> {
        let cell = &self.copied.cells[index];
        let current = self.c.spreadsheet_cell(from);
        current.filter(|&id| self.is_still_copied(cell, id))
    }

    /// Whether the cell `id` is the object that was copied: a free one that
    /// was only given another value, or one whose formula follows the new
    /// name of an object. A cell defined anew is another object
    /// (`Construction.replace`), and one that lost its value keeps its
    /// definition (`GeoNumeric.setUndefined`).
    fn is_still_copied(&self, cell: &CopiedCell, id: Id) -> bool {
        self.c.kind(id) == cell.kind
            && self.c.is_free_copy(id) == cell.free
            && if cell.free {
                self.c.value(id).is_defined()
            } else {
                !self.lost.is_empty()
                    && cell.formula().is_some_and(|formula| {
                        let names = read_names(formula);
                        names.iter().any(|name| self.lost.contains(name.as_str()))
                    })
            }
    }

    /// The formula with the definition of every object that is deleted by
    /// now in the place of its name, without brackets: `A1 * 2` with
    /// `A1 = B1 + 1` is pasted as `B1 + 1 * 2`. An absolute reference
    /// (`$A$1`) stays a reference.
    fn without_deleted(&mut self, formula: &str, text: bool) -> Option<String> {
        // The definitions a deleted name needs are written before it, but
        // for a variable of a command with the name of an object that reads
        // the command.
        let copied = self.copied;
        let mut open = HashSet::new();
        let mut pending = self.unwritten(formula, text);
        while let Some(&name) = pending.last() {
            let source = &copied.read[name];
            let mut needed = Vec::new();
            if open.insert(name) {
                needed = self.unwritten(source, text);
                needed.retain(|name| !open.contains(name));
            }
            if needed.is_empty() {
                let written = self.substituted(source, text);
                self.written.insert((text, name), written);
                pending.pop();
            }
            pending.extend(needed);
        }
        self.substituted(formula, text)
    }

    /// The deleted names of the formula that nothing is written for yet.
    fn unwritten(&self, formula: &str, text: bool) -> Vec<&'a str> {
        let names = read_names(formula);
        let deleted = names.iter().filter_map(|name| self.deleted.get(&**name));
        deleted
            .copied()
            .filter(|&name| !self.written.contains_key(&(text, name)))
            .collect()
    }

    fn substituted(&self, formula: &str, text: bool) -> Option<String> {
        let mut out = String::new();
        let mut at = 0;
        for (start, end, name) in read_tokens(formula) {
            let Some(source) = self.written.get(&(text, name.as_str())) else {
                continue;
            };
            let source = source.as_ref()?;
            out.push_str(&formula[at..start]);
            // `"t" + A1` prints a sum behind the text in brackets
            // (`ExpressionSerializer`).
            let sum = text && expr::lex::tokens(source).is_ok_and(|tokens| tokens.len() > 1);
            if sum {
                out.push('(');
            }
            out.push_str(source);
            if sum {
                out.push(')');
            }
            at = end;
            if out.len() > MAX_SOURCE_BYTES {
                return None;
            }
        }
        out.push_str(&formula[at..]);
        Some(out)
    }
}

fn read_names(formula: &str) -> Vec<String> {
    read_tokens(formula)
        .into_iter()
        .map(|(_, _, name)| name)
        .collect()
}

/// The names a formula reads, with their places. The ends of a range are
/// read by their addresses and stay.
fn read_tokens(formula: &str) -> Vec<(usize, usize, String)> {
    use expr::lex::Tok;
    let Ok(tokens) = expr::lex::tokens(formula) else {
        return Vec::new();
    };
    let colon = |at: Option<usize>| {
        at.and_then(|at| tokens.get(at))
            .is_some_and(|token| matches!(token.tok, Tok::Colon))
    };
    tokens
        .iter()
        .enumerate()
        .filter_map(|(at, token)| match &token.tok {
            Tok::Name { text, call: false } if !text.contains('$') => {
                let range = colon(Some(at + 1)) || colon(at.checked_sub(1));
                (!range || Reference::parse(text).is_none())
                    .then(|| (token.start, token.end, text.clone()))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{exec, load};

    fn at(cell: &str) -> Address {
        Address::parse(cell).unwrap()
    }

    /// `A1 = 1`, `A2 = A1 + 1` and so on.
    fn running_total(rows: usize) -> Construction {
        let mut lines = vec!["A1 = 1".to_owned()];
        lines.extend((2..=rows).map(|row| format!("A{row} = A{} + 1", row - 1)));
        load(&lines.join("\n")).unwrap()
    }

    #[test]
    fn a_copied_block_keeps_each_definition_once() {
        let rows = 1_500;
        let c = running_total(rows);
        let ids = (1..=rows).map(|row| c.id(&format!("A{row}")).unwrap());
        let copied = c.copied_cells(ids);
        assert_eq!(copied.cells.len(), rows);
        // What each cell keeps for itself is its own formula.
        assert_eq!(copied.read.len(), rows - 1);
        let bytes: usize = copied.read.iter().map(|(a, b)| a.len() + b.len()).sum();
        assert!(bytes < 32 * rows, "{bytes}");
        let last = c.copied_cells([c.id("A3").unwrap()]);
        assert_eq!(last.read.keys().collect::<Vec<_>>(), ["A1", "A2"]);
    }

    #[test]
    fn a_long_chain_of_deleted_cells_is_pasted_with_its_definitions() {
        let rows = 1_500;
        let c = running_total(rows);
        let ids = (1..=rows).map(|row| c.id(&format!("A{row}")).unwrap());
        let copied = c.copied_cells(ids);
        let empty = Construction::new();
        let mut paste = empty.paste(&copied);
        let line = |paste: &mut Paste, row: usize| {
            let from = at(&format!("A{row}"));
            paste.line(row - 1, from, at("C1"))
        };
        // The last cell comes first: nothing here recurses or repeats work.
        let sum = |row: usize| format!("C1 = 1{}", " + 1".repeat(row - 1));
        assert_eq!(line(&mut paste, rows), Ok(Some(sum(rows))));
        assert_eq!(line(&mut paste, 3), Ok(Some(sum(3))));
        // The text of one paste is bounded as a pasted text is.
        let refused = (1..=rows).rev().find_map(|row| line(&mut paste, row).err());
        assert_eq!(refused.as_deref(), Some(LIMIT));
    }

    /// By their texts these two definitions read each other.
    #[test]
    fn the_variable_of_a_command_can_have_the_name_of_a_reader() {
        let mut c = load("A1 = Sum(m^2, m, 1, 3)\nm = A1 + 1").unwrap();
        exec(&mut c, "A2 = m + 1").unwrap();
        let copied = c.copied_cells([c.id("A2").unwrap()]);
        let empty = Construction::new();
        let line = empty.paste(&copied).line(0, at("A2"), at("B2"));
        assert!(line.unwrap().is_some_and(|line| line.ends_with(" + 1 + 1")));
    }
}
