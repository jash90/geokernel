// Based on Function.java and FunctionNVar.java from GeoGebra, commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::curve_image::check_decimal_fraction;
use crate::algo::transform::Map;
use crate::expr::list::{Image, ImageTransform};
use crate::expr::{self, Bin, Entry, Lit, Node, Ty, NONE};
use crate::tol::STANDARD_PRECISION;
use crate::Construction;

const MAX_NODES: usize = 4096;

/// Rebuilds the value expression of a translated function for display.
pub(super) fn entry(c: &Construction, image: &Image) -> Option<Entry> {
    let source = expr::function_object_entry(c, image.source)?;
    if source.nodes.len() > MAX_NODES {
        return None;
    }
    let mut entry = source.clone();
    for &transform in image.transforms() {
        let ImageTransform::Affine(Map::Translate { x, y }) = transform else {
            return None;
        };
        if x.abs() >= STANDARD_PRECISION {
            shift_x(&mut entry, x)?;
        }
        if y.abs() >= STANDARD_PRECISION {
            let root = entry.root;
            entry.root = shift_y(c, &mut entry, root, y, expr::MAX_DEPTH)?;
        }
    }
    Some(entry)
}

/// Substitutes x - dx, merging a literal offset already attached to x.
fn shift_x(entry: &mut Entry, dx: f64) -> Option<()> {
    let original = entry.nodes.clone();
    let var = push(entry, Node::Var)?;
    let shifted = offset(entry, var, -check_decimal_fraction(dx))?;
    for (index, node) in original.iter().enumerate() {
        let replacement = match *node {
            Node::Var => shifted,
            Node::Bin(op @ (Bin::Add | Bin::Sub), a, b) if original[a as usize] == Node::Var => {
                let Node::Num(n) = original[b as usize] else {
                    continue;
                };
                let n = if op == Bin::Add { n } else { -n };
                let delta = n - dx;
                if delta.abs() < STANDARD_PRECISION {
                    var
                } else {
                    offset(entry, var, delta)?
                }
            }
            _ => continue,
        };
        entry.nodes[index] = entry.nodes[replacement as usize];
        entry.lits[index] = Lit::default();
    }
    Some(())
}

/// Adds dy to the values of an If while leaving its tests in place.
fn shift_y(c: &Construction, entry: &mut Entry, i: u32, dy: f64, depth: u32) -> Option<u32> {
    if i == NONE {
        return Some(NONE);
    }
    let depth = depth.checked_sub(1)?;
    let node = match entry.nodes[i as usize] {
        Node::If(mode, test, yes, no) => {
            let yes = shift_y(c, entry, yes, dy, depth)?;
            let no = shift_y(c, entry, no, dy, depth)?;
            Node::If(mode, test, yes, no)
        }
        Node::Bin(op @ (Bin::Add | Bin::Sub), left, right) => {
            let delta = if op == Bin::Add { dy } else { -dy };
            Node::Bin(op, left, shift_y(c, entry, right, delta, depth)?)
        }
        Node::Bin(Bin::Mul, left, right) if entry.nodes[left as usize] == Node::MinusOne => {
            Node::Bin(Bin::Mul, left, shift_y(c, entry, right, -dy, depth)?)
        }
        Node::Num(n) => Node::Num(check_decimal_fraction(n + dy)),
        Node::Obj(id) if c.kind(id).is_number() => {
            Node::Num(check_decimal_fraction(c.number(id)? + dy))
        }
        _ => return offset(entry, i, dy),
    };
    push(entry, node)
}

fn offset(entry: &mut Entry, i: u32, delta: f64) -> Option<u32> {
    let op = if delta < 0.0 { Bin::Sub } else { Bin::Add };
    let amount = push(entry, Node::Num(delta.abs()))?;
    push(entry, Node::Bin(op, i, amount))
}

fn push(entry: &mut Entry, node: Node) -> Option<u32> {
    let index = entry.nodes.len();
    if index >= MAX_NODES {
        return None;
    }
    entry.nodes.push(node);
    entry.lits.push(Lit::default());
    entry.tys.push(Ty::Num(0));
    Some(index as u32)
}
