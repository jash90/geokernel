// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoSort.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoText.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The order `AlgoSort` reads from its `TreeSet`. The comparators of numbers,
//! points and texts treat values closer than `1e-8` as equal and then answer
//! by construction index, so they are no total order: the result depends on
//! the order of insertion and on the shape of the red-black tree, whose
//! insertion (`java.util.TreeMap.put` and `fixAfterInsertion`, as the Java
//! specification fixes it) is reproduced here.

use std::cell::Cell;
use std::cmp::Ordering;

const NIL: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Entry {
    item: u32,
    left: u32,
    right: u32,
    parent: u32,
    red: bool,
}

struct Tree {
    nodes: Vec<Entry>,
    root: u32,
}

/// Buffers kept between sorts, so that a recomputation does not allocate.
#[derive(Default)]
struct Scratch {
    nodes: Vec<Entry>,
    stack: Vec<u32>,
    out: Vec<u32>,
}

thread_local! {
    static SCRATCH: Cell<Scratch> = const {
        Cell::new(Scratch {
            nodes: Vec::new(),
            stack: Vec::new(),
            out: Vec::new(),
        })
    };
}

impl Tree {
    fn parent(&self, x: u32) -> u32 {
        if x == NIL {
            NIL
        } else {
            self.nodes[x as usize].parent
        }
    }

    fn left(&self, x: u32) -> u32 {
        if x == NIL {
            NIL
        } else {
            self.nodes[x as usize].left
        }
    }

    fn right(&self, x: u32) -> u32 {
        if x == NIL {
            NIL
        } else {
            self.nodes[x as usize].right
        }
    }

    fn red(&self, x: u32) -> bool {
        x != NIL && self.nodes[x as usize].red
    }

    fn set_red(&mut self, x: u32, red: bool) {
        if x != NIL {
            self.nodes[x as usize].red = red;
        }
    }

    fn rotate_left(&mut self, p: u32) {
        if p == NIL {
            return;
        }
        let r = self.nodes[p as usize].right;
        let rl = self.nodes[r as usize].left;
        self.nodes[p as usize].right = rl;
        if rl != NIL {
            self.nodes[rl as usize].parent = p;
        }
        let pp = self.nodes[p as usize].parent;
        self.nodes[r as usize].parent = pp;
        if pp == NIL {
            self.root = r;
        } else if self.nodes[pp as usize].left == p {
            self.nodes[pp as usize].left = r;
        } else {
            self.nodes[pp as usize].right = r;
        }
        self.nodes[r as usize].left = p;
        self.nodes[p as usize].parent = r;
    }

    fn rotate_right(&mut self, p: u32) {
        if p == NIL {
            return;
        }
        let l = self.nodes[p as usize].left;
        let lr = self.nodes[l as usize].right;
        self.nodes[p as usize].left = lr;
        if lr != NIL {
            self.nodes[lr as usize].parent = p;
        }
        let pp = self.nodes[p as usize].parent;
        self.nodes[l as usize].parent = pp;
        if pp == NIL {
            self.root = l;
        } else if self.nodes[pp as usize].right == p {
            self.nodes[pp as usize].right = l;
        } else {
            self.nodes[pp as usize].left = l;
        }
        self.nodes[l as usize].right = p;
        self.nodes[p as usize].parent = l;
    }

    fn fix_after_insertion(&mut self, mut x: u32) {
        self.set_red(x, true);
        while x != NIL && x != self.root && self.red(self.parent(x)) {
            let p = self.parent(x);
            let g = self.parent(p);
            if p == self.left(g) {
                let y = self.right(g);
                if self.red(y) {
                    self.set_red(p, false);
                    self.set_red(y, false);
                    self.set_red(g, true);
                    x = g;
                } else {
                    if x == self.right(p) {
                        x = p;
                        self.rotate_left(x);
                    }
                    let p = self.parent(x);
                    self.set_red(p, false);
                    self.set_red(self.parent(p), true);
                    self.rotate_right(self.parent(p));
                }
            } else {
                let y = self.left(g);
                if self.red(y) {
                    self.set_red(p, false);
                    self.set_red(y, false);
                    self.set_red(g, true);
                    x = g;
                } else {
                    if x == self.left(p) {
                        x = p;
                        self.rotate_right(x);
                    }
                    let p = self.parent(x);
                    self.set_red(p, false);
                    self.set_red(self.parent(p), true);
                    self.rotate_left(self.parent(p));
                }
            }
        }
        let root = self.root;
        self.set_red(root, false);
    }
}

/// The items `0..len` in the order a `TreeSet` iterates them after they
/// were added in that order, handed to `then`; `compare(new, old)` is the
/// comparator. An item that compares equal to one in the set is dropped, as
/// `TreeSet.add` drops it.
pub(super) fn with_order<R>(
    len: u32,
    mut compare: impl FnMut(u32, u32) -> Ordering,
    then: impl FnOnce(&[u32]) -> R,
) -> R {
    let mut scratch = SCRATCH.with(Cell::take);
    scratch.nodes.clear();
    let mut tree = Tree {
        nodes: std::mem::take(&mut scratch.nodes),
        root: NIL,
    };
    for item in 0..len {
        if tree.root == NIL {
            tree.nodes.push(Entry {
                item,
                left: NIL,
                right: NIL,
                parent: NIL,
                red: false,
            });
            tree.root = 0;
            continue;
        }
        let mut t = tree.root;
        let (parent, cmp) = loop {
            let cmp = compare(item, tree.nodes[t as usize].item);
            let next = match cmp {
                Ordering::Less => tree.nodes[t as usize].left,
                Ordering::Greater => tree.nodes[t as usize].right,
                Ordering::Equal => break (NIL, cmp),
            };
            if next == NIL {
                break (t, cmp);
            }
            t = next;
        };
        if parent == NIL {
            continue;
        }
        let e = tree.nodes.len() as u32;
        tree.nodes.push(Entry {
            item,
            left: NIL,
            right: NIL,
            parent,
            red: false,
        });
        if cmp == Ordering::Less {
            tree.nodes[parent as usize].left = e;
        } else {
            tree.nodes[parent as usize].right = e;
        }
        tree.fix_after_insertion(e);
    }
    // in-order walk without recursion
    let (out, stack) = (&mut scratch.out, &mut scratch.stack);
    out.clear();
    stack.clear();
    let mut t = tree.root;
    while t != NIL || !stack.is_empty() {
        while t != NIL {
            stack.push(t);
            t = tree.nodes[t as usize].left;
        }
        let top = stack.pop().expect("non-empty stack");
        out.push(tree.nodes[top as usize].item);
        t = tree.nodes[top as usize].right;
    }
    let result = then(out);
    scratch.nodes = tree.nodes;
    SCRATCH.with(|cell| cell.set(scratch));
    result
}

/// `DoubleUtil.isZero`.
fn is_zero(v: f64) -> bool {
    -1e-8 < v && v < 1e-8
}

/// The answer for two elements the comparators find equal: by construction
/// index, so that the set keeps both.
pub(super) fn by_index(new: i64, old: i64) -> Ordering {
    if new > old {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// A finite number that sorts after its predecessor regardless of the
/// construction indices used to break near ties.
pub(super) fn strictly_after(value: f64, previous: f64) -> bool {
    value.is_finite() && value > previous && !is_zero(value - previous)
}

/// `GeoNumeric.getComparator`.
pub(super) fn numbers(a: f64, b: f64, ia: i64, ib: i64) -> Ordering {
    let comp = a - b;
    if is_zero(comp) {
        return by_index(ia, ib);
    }
    if comp < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// `GeoPoint.getComparatorX`: by `x`, then by `y`.
pub(super) fn points(a: (f64, f64), b: (f64, f64), ia: i64, ib: i64) -> Ordering {
    let comp_x = a.0 - b.0;
    if is_zero(comp_x) {
        let comp_y = a.1 - b.1;
        if !is_zero(comp_y) {
            return if comp_y < 0.0 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return by_index(ia, ib);
    }
    if comp_x < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(len: u32, compare: impl FnMut(u32, u32) -> Ordering) -> Vec<u32> {
        with_order(len, compare, <[u32]>::to_vec)
    }

    #[test]
    fn a_total_order_comes_out_sorted() {
        let values = [5.0, 3.0, 8.0, 1.0, 4.0, 7.0, 9.0, 2.0, 6.0, 0.0];
        let got = order(values.len() as u32, |a, b| {
            numbers(values[a as usize], values[b as usize], -1, -1)
        });
        let sorted: Vec<f64> = got.iter().map(|&k| values[k as usize]).collect();
        assert_eq!(sorted, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    }

    #[test]
    fn near_ties_follow_the_tree() {
        // kernelparitybis-sortties-001, `v`: neighbours closer than 1e-8
        let values = [1.8e-8, 6e-9, 3.6e-8, 0.0, 2.4e-8, 1.2e-8, 3e-8].map(|d| 1.0 + d);
        let got = order(7, |a, b| {
            numbers(values[a as usize], values[b as usize], -1, -1)
        });
        assert_eq!(got, [1, 3, 0, 5, 4, 2, 6]);
    }

    #[test]
    fn equal_items_are_dropped() {
        let got = order(3, |a, b| {
            if a == 2 && b == 0 {
                Ordering::Equal
            } else {
                a.cmp(&b)
            }
        });
        assert_eq!(got, [0, 1]);
    }
}
