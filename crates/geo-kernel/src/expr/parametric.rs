use super::{children, entry, Bin, Entry, Node, Un};
use crate::{Construction, Def, Id};

/// Whether ParametricProcessor can turn the coordinates into a line or
/// conic using the polynomial or trigonometric coefficient extractors.
pub(crate) fn has_special_form(c: &Construction, coordinates: [Id; 2]) -> bool {
    let [x, y] = coordinates.map(|id| {
        let Def::Expr(def) = c.def(id) else {
            return Form::default();
        };
        form(entry(c, def))
    });
    (x.polynomial.is_some() && y.polynomial.is_some()) || (x.trig.is_some() && y.trig.is_some())
}

#[derive(Clone, Copy, Default)]
struct Form {
    independent: bool,
    polynomial: Option<u8>,
    trig: Option<u8>,
}

fn form(entry: &Entry) -> Form {
    let mut forms = Vec::<Form>::with_capacity(entry.nodes.len());
    for node in &entry.nodes {
        let get = |child: u32| forms.get(child as usize).copied().unwrap_or_default();
        let independent =
            !matches!(node, Node::Var) && children(node).all(|child| get(child).independent);
        let (polynomial, trig) = match *node {
            _ if independent => (Some(0), Some(0)),
            Node::Var => (Some(1), None),
            Node::Bin(Bin::Add | Bin::Sub, a, b) => {
                let (a, b) = (get(a), get(b));
                (
                    a.polynomial.zip(b.polynomial).map(|(x, y)| x.max(y)),
                    a.trig.zip(b.trig).map(|(x, y)| x | y).filter(|&v| v < 3),
                )
            }
            Node::Bin(Bin::Mul, a, b) => {
                let (a, b) = (get(a), get(b));
                if a.independent {
                    (b.polynomial, b.trig)
                } else if b.independent {
                    (a.polynomial, a.trig)
                } else {
                    (
                        (a.polynomial == Some(1) && b.polynomial == Some(1)).then_some(2),
                        None,
                    )
                }
            }
            Node::Bin(Bin::Pow, a, b)
                if get(a).polynomial == Some(1)
                    && matches!(entry.nodes[b as usize], Node::Num(2.0)) =>
            {
                (Some(2), None)
            }
            Node::Un(op, a) if matches!(entry.nodes[a as usize], Node::Var) => (
                None,
                match op {
                    Un::Sin | Un::Cos => Some(1),
                    Un::Sinh | Un::Cosh => Some(2),
                    _ => None,
                },
            ),
            _ => (None, None),
        };
        forms.push(Form {
            independent,
            polynomial,
            trig,
        });
    }
    forms[entry.root as usize]
}
