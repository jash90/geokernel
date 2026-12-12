// The command wiring follows GeoGebra's EUPL 1.2 AlgoFunctionMinMax
// at commit 112919f2d450ec7430a5cd3b65dba226fdc43b74.

use crate::algo::optimize::local_min;
use crate::expr::eval::{Ctx, Env, Val};

impl<const M: bool> Ctx<'_, M> {
    pub(crate) fn extremum(&self, minimum: bool, f: u32, a: u32, b: u32) -> Val {
        let (a, b) = (self.full_number(a), self.full_number(b));
        if !a.is_finite() || !b.is_finite() || a >= b {
            return Val::V(f64::NAN, f64::NAN);
        }
        let sample = |x| {
            Ctx {
                env: &Env::Value(x),
                ..*self
            }
            .fast(f)
        };
        // `ExtremumFinder.findMaximum` minimizes the negated function; a
        // spent work budget reads as an undefined sample.
        let signed = |x| {
            if self.stop(1) {
                f64::NAN
            } else if minimum {
                sample(x)
            } else {
                -sample(x)
            }
        };
        local_min(a, b, 5e-8, signed).map_or(Val::V(f64::NAN, f64::NAN), |x| Val::V(x, sample(x)))
    }
}
