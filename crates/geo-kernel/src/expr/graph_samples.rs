//! Direct sampling of elementary functions for start points. The expressions
//! are identified once. The root and extremum solvers still visit their
//! full Desktop grid and share the caller's work allowance.

use super::{math, Bin, Construction, Entry, Id, IntersectionWork, Node, Un, Value};

#[derive(Clone, Copy)]
enum Basis {
    One,
    Linear,
    Square,
    Reciprocal,
    InverseSquare,
    InverseRoot,
    Sin,
    Cos,
    Exp,
    Tan,
    Sqrt,
}

#[derive(Clone, Copy)]
struct Term {
    scale: f64,
    basis: Basis,
}

pub(crate) struct Samples {
    first: Term,
    second: Option<Term>,
}

impl IntersectionWork {
    pub(crate) fn elementary(&self, c: &Construction, id: Id) -> Option<Samples> {
        if c.value(id) != Value::Function {
            return None;
        }
        let e = super::function_object_entry(c, id)?;
        if e.nodes.len() > 32 || !self.charge(e.nodes.len() as u64) {
            return None;
        }
        let term = |i| Term::read(c, e, i);
        match e.nodes[e.root as usize] {
            Node::Bin(op @ (Bin::Add | Bin::Sub), a, b) => {
                let mut second = term(b)?;
                if op == Bin::Sub {
                    second.scale = -second.scale;
                }
                Some(Samples {
                    first: term(a)?,
                    second: Some(second),
                })
            }
            _ => Some(Samples {
                first: term(e.root)?,
                second: None,
            }),
        }
    }
}

impl Term {
    fn read(c: &Construction, e: &Entry, mut i: u32) -> Option<Self> {
        let node = |i: u32| e.nodes[i as usize];
        let literal = |j| match node(j) {
            Node::Num(n) if n.is_finite() => Some(n),
            Node::MinusOne => Some(-1.0),
            Node::Obj(id) => c.number(id).filter(|n| n.is_finite()),
            _ => None,
        };
        let number = |j| match node(j) {
            Node::Bin(Bin::Mul, a, b) => Some(literal(a)? * literal(b)?),
            _ => literal(j),
        };
        let var = |j| matches!(node(j), Node::Var);
        let mut scale = 1.0;
        // The derivative constructor retains factors of +/-1 and /2.
        // Leave general products and powers to the expression evaluator.
        for _ in 0..4 {
            match node(i) {
                Node::Bin(Bin::Mul, a, b) if number(b).is_some() => {
                    scale *= number(b)?;
                    i = a;
                }
                Node::Bin(Bin::Mul, a, b) if number(a).is_some() => {
                    scale *= number(a)?;
                    i = b;
                }
                Node::Bin(Bin::Div, a, b) if number(b) == Some(2.0) => {
                    scale *= 0.5;
                    i = a;
                }
                _ => break,
            }
        }
        let basis = match node(i) {
            Node::Var => Basis::Linear,
            Node::Un(op, a) if var(a) => match op {
                Un::Sin => Basis::Sin,
                Un::Cos => Basis::Cos,
                Un::Exp => Basis::Exp,
                Un::Tan => Basis::Tan,
                Un::Sqrt => Basis::Sqrt,
                _ => return None,
            },
            Node::Bin(Bin::Pow, a, b) if var(a) => match number(b)? {
                2.0 => Basis::Square,
                -0.5 => Basis::InverseRoot,
                _ => return None,
            },
            Node::Bin(Bin::Div, a, b) => {
                scale *= number(a)?;
                match node(b) {
                    Node::Var => Basis::Reciprocal,
                    Node::Bin(Bin::Pow, x, n) if var(x) && number(n) == Some(2.0) => {
                        Basis::InverseSquare
                    }
                    _ => return None,
                }
            }
            _ => {
                scale *= number(i)?;
                Basis::One
            }
        };
        scale.is_finite().then_some(Self { scale, basis })
    }

    fn sample<const SLOPE: bool>(self, work: &IntersectionWork, x: f64) -> (f64, f64) {
        use Basis::*;
        // Precomputed coefficients and the supplied x need no tree walk.
        // Charge every arithmetic operation and four units per function
        // call, as for the scalar fast path. sin_cos shares reduction.
        let slope = u64::from(SLOPE);
        let units = match self.basis {
            One | Linear => 1,
            Square => 1 + slope,
            Reciprocal => 1 + 2 * slope,
            InverseSquare => 2 + 3 * slope,
            Sqrt => 1 + slope,
            InverseRoot => 4 + 2 * slope,
            Sin | Cos | Exp => 4,
            Tan => 4 + slope,
        };
        if !work.charge(units + u64::from(self.scale != 1.0) * (1 + slope)) {
            return (f64::NAN, f64::NAN);
        }
        let (y, dy) = match self.basis {
            One => (1.0, 0.0),
            Linear => (x, 1.0),
            Square => (x * x, x + x),
            Reciprocal => (1.0 / x, -1.0 / (x * x)),
            InverseSquare => (1.0 / (x * x), -2.0 / (x * x * x)),
            // The derivative of sqrt uses x^(-0.5), which approaches
            // positive infinity for either signed zero. This differs
            // from spelling it as 1 / sqrt(x).
            Sqrt => (x.sqrt(), 0.5 / x.sqrt().abs()),
            InverseRoot => {
                let v = math::my_pow(x, -0.5);
                (v, -0.5 * (v / x.abs()))
            }
            Sin if SLOPE => x.sin_cos(),
            Cos if SLOPE => {
                let (s, c) = x.sin_cos();
                (c, -s)
            }
            Sin => (math::trig(x, false), 0.0),
            Cos => (math::trig(x, true), 0.0),
            Exp => {
                let v = x.exp();
                (v, v)
            }
            Tan => {
                let v = math::tan(x);
                (v, v.mul_add(v, 1.0))
            }
        };
        (self.scale * y, self.scale * dy)
    }
}

impl Samples {
    pub(crate) fn sample<const SLOPE: bool>(&self, work: &IntersectionWork, x: f64) -> (f64, f64) {
        let (y, dy) = self.first.sample::<SLOPE>(work, x);
        if let Some(other) = self.second {
            if !work.charge(1 + u64::from(SLOPE)) {
                return (f64::NAN, f64::NAN);
            }
            let (z, dz) = other.sample::<SLOPE>(work, x);
            (y + z, dy + dz)
        } else {
            (y, dy)
        }
    }
}

#[test]
fn the_square_root_and_its_derivative_distinguish_signed_zero() {
    let c = crate::script::load("f(x) = sqrt(x)\ng(x) = x^(-0.5)\nh = NDerivative(f)").unwrap();
    let work = IntersectionWork::new();
    for x in [0.0, -0.0] {
        let f = work.elementary(&c, c.id("f").unwrap()).unwrap();
        let (y, dy) = f.sample::<true>(&work, x);
        assert_eq!(y.to_bits(), x.to_bits());
        assert_eq!(dy, f64::INFINITY);
        for name in ["g", "h"] {
            let g = work.elementary(&c, c.id(name).unwrap()).unwrap();
            assert_eq!(g.sample::<false>(&work, x).0, f64::INFINITY);
        }
    }
}
