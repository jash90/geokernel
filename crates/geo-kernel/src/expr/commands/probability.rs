use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

pub(in crate::expr) mod tree;

use super::{Ctx, Node, Parser, Ty, Val};
use crate::expr::distributions::{self, Family};
use crate::expr::{eval::with_library_budget, math, special, NONE};

pub(super) const NAMES: &[&str] = &[
    "Normal",
    "InverseNormal",
    "Exponential",
    "InverseExponential",
    "Cauchy",
    "InverseCauchy",
    "Logistic",
    "InverseLogistic",
    "LogNormal",
    "InverseLogNormal",
    "Weibull",
    "InverseWeibull",
    "Gamma",
    "InverseGamma",
    "ChiSquared",
    "InverseChiSquared",
    "Erlang",
    "TDistribution",
    "InverseTDistribution",
    "FDistribution",
    "InverseFDistribution",
];
const QUANTILE_STEPS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Probability {
    Normal { function: bool },
    InverseNormal,
    Exponential { function: bool },
    InverseExponential,
    Cauchy { function: bool },
    InverseCauchy,
    Logistic { function: bool },
    InverseLogistic,
    LogNormal { function: bool },
    InverseLogNormal,
    Weibull { function: bool },
    InverseWeibull,
    Gamma { function: bool },
    InverseGamma,
    ChiSquared { function: bool },
    InverseChiSquared,
    Erlang { function: bool },
    TDistribution { function: bool },
    InverseTDistribution,
    FDistribution { function: bool },
    InverseFDistribution,
}

impl Probability {
    pub(in crate::expr) fn is_function(self) -> bool {
        matches!(
            self,
            Self::Normal { function: true }
                | Self::Exponential { function: true }
                | Self::Cauchy { function: true }
                | Self::Logistic { function: true }
                | Self::LogNormal { function: true }
                | Self::Weibull { function: true }
                | Self::Gamma { function: true }
                | Self::ChiSquared { function: true }
                | Self::Erlang { function: true }
                | Self::TDistribution { function: true }
                | Self::FDistribution { function: true }
        )
    }

    /// Whether the command has one parameter, kept in the second slot.
    pub(in crate::expr) fn has_one_parameter(self) -> bool {
        matches!(
            self,
            Self::Exponential { .. }
                | Self::InverseExponential
                | Self::ChiSquared { .. }
                | Self::InverseChiSquared
                | Self::TDistribution { .. }
                | Self::InverseTDistribution
        )
    }

    pub(in crate::expr) fn cost(self) -> u64 {
        match self {
            Self::InverseNormal => QUANTILE_STEPS + 1,
            _ => 1,
        }
    }
}

pub(super) fn parse(p: &mut Parser, name: &str) -> Result<Option<u32>, String> {
    if !NAMES.contains(&name) {
        return Ok(None);
    }
    let args = p.arguments()?;
    let op = match (name, args.as_slice()) {
        ("Normal", [_, _, x] | [_, _, x, _]) => Probability::Normal {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseNormal", [_, _, _]) => Probability::InverseNormal,
        ("Exponential", [_, x] | [_, x, _]) => Probability::Exponential {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseExponential", [_, _]) => Probability::InverseExponential,
        ("Cauchy", [_, _, x] | [_, _, x, _]) => Probability::Cauchy {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseCauchy", [_, _, _]) => Probability::InverseCauchy,
        ("Logistic", [_, _, x] | [_, _, x, _]) => Probability::Logistic {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseLogistic", [_, _, _]) => Probability::InverseLogistic,
        ("LogNormal", [_, _, x] | [_, _, x, _]) => Probability::LogNormal {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseLogNormal", [_, _, _]) => Probability::InverseLogNormal,
        ("Weibull", [_, _, x] | [_, _, x, _]) => Probability::Weibull {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseWeibull", [_, _, _]) => Probability::InverseWeibull,
        ("Gamma", [_, _, x] | [_, _, x, _]) => Probability::Gamma {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseGamma", [_, _, _]) => Probability::InverseGamma,
        ("ChiSquared", [_, x] | [_, x, _]) => Probability::ChiSquared {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseChiSquared", [_, _]) => Probability::InverseChiSquared,
        ("Erlang", [_, _, x] | [_, _, x, _]) => Probability::Erlang {
            function: matches!(p.node(*x), Node::Var),
        },
        ("TDistribution", [_, x] | [_, x, _]) => Probability::TDistribution {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseTDistribution", [_, _]) => Probability::InverseTDistribution,
        ("FDistribution", [_, _, x] | [_, _, x, _]) => Probability::FDistribution {
            function: matches!(p.node(*x), Node::Var),
        },
        ("InverseFDistribution", [_, _, _]) => Probability::InverseFDistribution,
        _ => return Err(format!("wrong number of arguments to `{name}`")),
    };
    let mut slots = [NONE; 4];
    // Distribution families share the parameter, sample and flag slots.
    let offset = usize::from(op.has_one_parameter());
    slots[offset..offset + args.len()].copy_from_slice(&args);
    Ok(Some(p.push(Node::Probability(op, slots))))
}

pub(in crate::expr) fn value_type(
    op: Probability,
    [mean, scale, x, flag]: [Option<Ty>; 4],
) -> Result<Ty, String> {
    let has_mean = !op.has_one_parameter();
    let valid = (!has_mean || matches!(mean, Some(Ty::Num(_))))
        && matches!((scale, x), (Some(Ty::Num(_)), Some(Ty::Num(_))))
        && match flag {
            None => true,
            Some(Ty::Bool) => matches!(
                op,
                Probability::Normal { .. }
                    | Probability::Exponential { .. }
                    | Probability::Cauchy { .. }
                    | Probability::Logistic { .. }
                    | Probability::LogNormal { .. }
                    | Probability::Weibull { .. }
                    | Probability::Gamma { .. }
                    | Probability::ChiSquared { .. }
                    | Probability::Erlang { .. }
                    | Probability::TDistribution { .. }
                    | Probability::FDistribution { .. }
            ),
            Some(Ty::Num(_)) => matches!(op, Probability::Normal { function: false }),
            _ => false,
        };
    if valid {
        Ok(Ty::Num(0))
    } else {
        Err("a distribution needs numeric parameters and an optional cumulative flag".into())
    }
}

/// The distribution a scalar command builds and keeps between computes
/// (`AlgoDistribution.getDist`). The logistic, log-normal and Erlang commands
/// have algorithms of their own that keep none.
pub(in crate::expr) fn kept_distribution(op: Probability) -> Option<Family> {
    match op {
        Probability::Normal { function: false } | Probability::InverseNormal => {
            Some(Family::Normal)
        }
        Probability::Exponential { function: false } | Probability::InverseExponential => {
            Some(Family::Exponential)
        }
        Probability::Cauchy { function: false } | Probability::InverseCauchy => {
            Some(Family::Cauchy)
        }
        Probability::Weibull { function: false } | Probability::InverseWeibull => {
            Some(Family::Weibull)
        }
        Probability::Gamma { function: false } | Probability::InverseGamma => Some(Family::Gamma),
        Probability::ChiSquared { function: false } | Probability::InverseChiSquared => {
            Some(Family::ChiSquared)
        }
        Probability::TDistribution { function: false } | Probability::InverseTDistribution => {
            Some(Family::T)
        }
        Probability::FDistribution { function: false } | Probability::InverseFDistribution => {
            Some(Family::F)
        }
        _ => None,
    }
}

/// The value of the distribution command at `node`.
pub(in crate::expr) fn value<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: Probability,
    [mean, deviation, x, flag]: [u32; 4],
    node: u32,
) -> f64 {
    let deviation = ctx.full_number(deviation);
    let x = ctx.full_number(x);
    let fourth = if flag != NONE {
        ctx.full(flag).val
    } else {
        Val::B(true, true)
    };
    let rate = op.has_one_parameter();
    let mean = if rate { 0.0 } else { ctx.full_number(mean) };
    let Some(family) = kept_distribution(op) else {
        return evaluate(ctx, op, mean, deviation, x, fourth);
    };
    // One-parameter commands key their distribution by that parameter alone.
    let params = if rate {
        [deviation, 0.0]
    } else {
        [mean, deviation]
    };
    let (upper, fourth_bits) = match fourth {
        Val::N(upper) => (upper, upper.to_bits()),
        Val::B(cumulative, _) => (0.0, u64::from(cumulative)),
        Val::V(..) | Val::C(..) => (0.0, u64::MAX),
    };
    // `AlgoDistribution` subclasses check that their numeric inputs are
    // defined before they ask for the distribution.
    let defined = !(params.iter().any(|p| p.is_nan()) || x.is_nan() || upper.is_nan());
    let inputs = [
        params[0].to_bits(),
        params[1].to_bits(),
        x.to_bits(),
        fourth_bits,
    ];
    distributions::compute(ctx, node, family, params, defined, inputs, |[a, b]| {
        if rate {
            evaluate(ctx, op, 0.0, a, x, fourth)
        } else {
            evaluate(ctx, op, a, b, x, fourth)
        }
    })
}

/// The value of the command for the given parameters: `deviation` is the
/// rate of an exponential command and the degrees of freedom of a
/// chi-squared or Student t command.
fn evaluate<const M: bool>(
    ctx: &Ctx<'_, M>,
    op: Probability,
    mean: f64,
    deviation: f64,
    x: f64,
    fourth: Val,
) -> f64 {
    match op {
        Probability::Exponential { function } => {
            return exponential(deviation, x, matches!(fourth, Val::B(true, _)), function);
        }
        Probability::InverseExponential => return inverse_exponential(deviation, x),
        Probability::ChiSquared { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return with_library_budget(ctx.meter, || {
                if function {
                    chi_squared_function(deviation, x, cumulative)
                } else {
                    gamma(deviation / 2.0, 2.0, x, cumulative)
                }
            });
        }
        // The library's chi-squared distribution is a gamma distribution
        // with half the degrees of freedom as shape and scale 2.
        Probability::InverseChiSquared => {
            return with_library_budget(ctx.meter, || inverse_gamma(deviation / 2.0, 2.0, x));
        }
        Probability::TDistribution { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return with_library_budget(ctx.meter, || {
                if function {
                    student_function(deviation, x, cumulative)
                } else {
                    student(deviation, x, cumulative)
                }
            });
        }
        Probability::InverseTDistribution => {
            return with_library_budget(ctx.meter, || inverse_student(deviation, x));
        }
        _ => {}
    }
    match op {
        Probability::Cauchy { function } => {
            return cauchy(
                mean,
                deviation,
                x,
                matches!(fourth, Val::B(true, _)),
                function,
            );
        }
        Probability::InverseCauchy => return inverse_cauchy(mean, deviation, x),
        Probability::Logistic { function } => {
            return logistic(
                mean,
                deviation,
                x,
                matches!(fourth, Val::B(true, _)),
                function,
            );
        }
        Probability::InverseLogistic => return inverse_logistic(mean, deviation, x),
        Probability::LogNormal { function } => {
            return log_normal(
                mean,
                deviation,
                x,
                matches!(fourth, Val::B(true, _)),
                function,
            );
        }
        Probability::InverseLogNormal => return inverse_log_normal(mean, deviation, x),
        Probability::Weibull { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return if function {
                weibull_function(mean, deviation, x, cumulative)
            } else {
                weibull(mean, deviation, x, cumulative)
            };
        }
        Probability::InverseWeibull => return inverse_weibull(mean, deviation, x),
        Probability::Gamma { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return with_library_budget(ctx.meter, || {
                if function {
                    gamma_function(mean, deviation, x, cumulative)
                } else {
                    gamma(mean, deviation, x, cumulative)
                }
            });
        }
        Probability::InverseGamma => {
            return with_library_budget(ctx.meter, || inverse_gamma(mean, deviation, x));
        }
        Probability::Erlang { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return with_library_budget(ctx.meter, || {
                if function {
                    erlang_function(mean, deviation, x, cumulative)
                } else {
                    erlang(mean, deviation, x, cumulative)
                }
            });
        }
        Probability::FDistribution { function } => {
            let cumulative = matches!(fourth, Val::B(true, _));
            return with_library_budget(ctx.meter, || {
                if function {
                    fisher_function(mean, deviation, x, cumulative)
                } else {
                    fisher(mean, deviation, x, cumulative)
                }
            });
        }
        Probability::InverseFDistribution => {
            return with_library_budget(ctx.meter, || inverse_fisher(mean, deviation, x));
        }
        _ => {}
    }
    if matches!(op, Probability::Normal { function: true }) {
        let delta = x - mean;
        return if matches!(fourth, Val::B(true, _)) {
            (1.0 + libm::erf(delta / (SQRT_2 * deviation.abs()))) * 0.5
        } else {
            libm::exp(-(delta * delta) / (2.0 * (deviation * deviation)))
                / ((2.0 * PI).sqrt() * deviation.abs())
        };
    }
    if mean.is_nan() || x.is_nan() || deviation.is_nan() || deviation <= 0.0 {
        return f64::NAN;
    }
    if op == Probability::InverseNormal {
        if !(0.0..=1.0).contains(&x) || ctx.stop(QUANTILE_STEPS) {
            return f64::NAN;
        }
        if ctx.meter.is_none() {
            crate::expr::charge(QUANTILE_STEPS);
        }
        return inverse(mean, deviation, x);
    }
    match fourth {
        Val::B(true, _) => cdf(mean, deviation, x),
        Val::B(false, _) => {
            let z = (x - mean) / deviation;
            let log_normalizer = libm::log(deviation) + 0.5 * libm::log(2.0 * PI);
            libm::exp(-0.5 * z * z - log_normalizer)
        }
        Val::N(upper) if upper >= x => cdf(mean, deviation, upper) - cdf(mean, deviation, x),
        _ => f64::NAN,
    }
}

fn exponential(rate: f64, x: f64, cumulative: bool, function: bool) -> f64 {
    if function {
        if x < 0.0 {
            return 0.0;
        }
        let survival = libm::exp(-(x * rate));
        return if cumulative {
            1.0 - survival
        } else {
            survival * rate
        };
    }
    // The scalar command passes reciprocal rate as a distribution scale.
    let scale = 1.0 / rate;
    if scale <= 0.0 || scale.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        return 0.0;
    }
    let survival = libm::exp(-x / scale);
    if cumulative {
        1.0 - survival
    } else {
        survival / scale
    }
}

fn inverse_exponential(rate: f64, probability: f64) -> f64 {
    let scale = 1.0 / rate;
    if scale <= 0.0 || scale.is_nan() || !(0.0..=1.0).contains(&probability) {
        return f64::NAN;
    }
    if probability == 1.0 {
        return f64::INFINITY;
    }
    // The reference takes the logarithm after rounding the complement.
    -scale * libm::log(1.0 - probability)
}

fn cauchy(location: f64, scale: f64, x: f64, cumulative: bool, function: bool) -> f64 {
    if !function && scale <= 0.0 {
        return f64::NAN;
    }
    let offset = x - location;
    if cumulative {
        return libm::atan(offset / scale.abs()) / PI + 0.5;
    }
    let squares = scale * scale + offset * offset;
    // The function's denominator includes pi before division. The scalar
    // density divides the scale first, which matters when squares is large.
    if function {
        scale.abs() / (squares * PI)
    } else {
        (scale / PI) / squares
    }
}

fn inverse_cauchy(location: f64, scale: f64, probability: f64) -> f64 {
    if location.is_nan() || scale.is_nan() || scale <= 0.0 || !(0.0..=1.0).contains(&probability) {
        return f64::NAN;
    }
    match probability {
        0.0 => f64::NEG_INFINITY,
        1.0 => f64::INFINITY,
        _ => location + scale * libm::tan(PI * (probability - 0.5)),
    }
}

fn logistic(mean: f64, scale: f64, x: f64, cumulative: bool, function: bool) -> f64 {
    let scale = scale.abs();
    let tail = libm::exp(-(x - mean) / scale);
    let plus_one = tail + 1.0;
    if cumulative {
        1.0 / plus_one
    } else if function {
        // The function multiplies the scale into the denominator. The
        // scalar density divides by it first.
        tail / (scale * (plus_one * plus_one))
    } else {
        tail / scale / (plus_one * plus_one)
    }
}

fn inverse_logistic(mean: f64, scale: f64, probability: f64) -> f64 {
    if mean.is_nan() || scale.is_nan() || probability.is_nan() {
        return f64::NAN;
    }
    // The reference returns 0, not undefined, outside its domain.
    if scale <= 0.0 || probability <= 0.0 || probability > 1.0 {
        return 0.0;
    }
    mean - libm::log(1.0 / probability - 1.0) * scale
}

fn log_normal(mean: f64, deviation: f64, x: f64, cumulative: bool, function: bool) -> f64 {
    // The scalar form is undefined for undefined inputs or a non-positive
    // deviation. The function form uses the absolute deviation unguarded.
    if !function && (mean.is_nan() || deviation.is_nan() || x.is_nan() || deviation <= 0.0) {
        return f64::NAN;
    }
    // The support starts after 0, including 0 itself.
    if x <= 0.0 {
        return 0.0;
    }
    let offset = libm::log(x) - mean;
    if cumulative {
        return libm::erf(offset / (SQRT_2 * deviation.abs())) * 0.5 + 0.5;
    }
    let product = x * (2.0 * PI).sqrt() * deviation.abs();
    libm::exp(-(offset * offset) / (deviation * deviation * 2.0)) / product
}

fn inverse_log_normal(mean: f64, deviation: f64, probability: f64) -> f64 {
    if mean.is_nan() || deviation.is_nan() || probability.is_nan() {
        return f64::NAN;
    }
    // The reference returns 0, not undefined, outside its domain.
    if deviation <= 0.0 || probability <= 0.0 || probability > 1.0 {
        return 0.0;
    }
    libm::exp(erf_inv(2.0 * (probability - 0.5)) * SQRT_2 * deviation + mean)
}

/// The scalar forms follow the reference's distribution library, which
/// rejects a non-positive shape or scale.
fn weibull(shape: f64, scale: f64, x: f64, cumulative: bool) -> f64 {
    if shape.is_nan() || scale.is_nan() || x.is_nan() || shape <= 0.0 || scale <= 0.0 {
        return f64::NAN;
    }
    if cumulative {
        // The support starts after 0, including 0 itself.
        if x <= 0.0 {
            return 0.0;
        }
        return 1.0 - libm::exp(-math::java_pow(x / scale, shape));
    }
    if x < 0.0 {
        return 0.0;
    }
    let ratio = x / scale;
    let power = math::java_pow(ratio, shape - 1.0);
    shape / scale * power * libm::exp(-(power * ratio))
}

/// The function form evaluates the reference's expression tree without
/// guards: `1 - e^(-(x/l)^k)` or `k/l ((x/l)^(k-1) e^(-(x/l)^k))`, and 0
/// below x = 0.
fn weibull_function(shape: f64, scale: f64, x: f64, cumulative: bool) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let ratio = x / scale;
    let survival = libm::exp(-function_power(ratio, shape));
    if cumulative {
        1.0 - survival
    } else {
        shape / scale * (function_power(ratio, shape - 1.0) * survival)
    }
}

fn inverse_weibull(shape: f64, scale: f64, probability: f64) -> f64 {
    if shape.is_nan() || scale.is_nan() || probability.is_nan() || shape <= 0.0 || scale <= 0.0 {
        return f64::NAN;
    }
    match probability {
        p if !(0.0..=1.0).contains(&p) => f64::NAN,
        0.0 => 0.0,
        1.0 => f64::INFINITY,
        p => scale * math::java_pow(-libm::log1p(-p), 1.0 / shape),
    }
}

/// The scalar forms follow the reference's distribution library, which
/// rejects a non-positive shape or scale and throws when its continued
/// fraction diverges.
fn gamma(shape: f64, scale: f64, x: f64, cumulative: bool) -> f64 {
    if shape.is_nan() || scale.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let Some(distribution) = special::GammaDistribution::new(shape, scale) else {
        return f64::NAN;
    };
    if cumulative {
        distribution.cumulative_probability(x).unwrap_or(f64::NAN)
    } else {
        distribution.density(x)
    }
}

/// The function form evaluates the reference's expression tree without
/// guards: `gamma(k, x/t) / Γ(k)` or `e^(-x/t) x^(k-1) / (Γ(k) t^k)`, and 0
/// below x = 0.
fn gamma_function(shape: f64, scale: f64, x: f64, cumulative: bool) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let ratio = x / scale;
    if cumulative {
        return special::gamma_incomplete(shape, ratio) / special::gamma(shape);
    }
    libm::exp(-ratio) * function_power(x, shape - 1.0)
        / (special::gamma(shape) * function_power(scale, shape))
}

/// The function form evaluates the reference's expression tree without
/// guards: `gamma(k/2, x/2) / Γ(k/2)` or `x^(k/2-1) e^(-x/2) / (Γ(k/2) 2^(k/2))`,
/// and 0 below x = 0.
fn chi_squared_function(freedom: f64, x: f64, cumulative: bool) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let half = freedom / 2.0;
    if cumulative {
        return special::gamma_incomplete(half, x / 2.0) / special::gamma(half);
    }
    function_power(x, half - 1.0) * libm::exp(-x / 2.0)
        / (special::gamma(half) * function_power(2.0, half))
}

/// `AlgoRealDistribution1Param` with the library's t distribution: undefined
/// for non-positive degrees of freedom or where the library throws.
fn student(freedom: f64, x: f64, cumulative: bool) -> f64 {
    if freedom.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let Some(distribution) = special::TDistribution::new(freedom) else {
        return f64::NAN;
    };
    if cumulative {
        distribution.cumulative_probability(x).unwrap_or(f64::NAN)
    } else {
        distribution.density(x)
    }
}

/// The function form evaluates `AlgoTDistributionDF`'s expression tree:
/// `0.5 + (I(n/2, 0.5, 1) - I(n/2, 0.5, n / (n + x²))) sgn(x) / 2` or
/// `(x² / n + 1)^(-(n + 1) / 2) Γ((n + 1) / 2) / (sqrt(n π) Γ(n / 2))`,
/// with no guards.
fn student_function(freedom: f64, x: f64, cumulative: bool) -> f64 {
    let square = function_power(x, 2.0);
    if cumulative {
        let half = freedom / 2.0;
        let difference = special::beta_incomplete_regularized(half, 0.5, 1.0)
            - special::beta_incomplete_regularized(half, 0.5, freedom / (freedom + square));
        return 0.5 + difference * (math::sgn(x) / 2.0);
    }
    let lifted = (freedom + 1.0) / 2.0;
    function_power(square / freedom + 1.0, -lifted) * special::gamma(lifted)
        / (libm::sqrt(freedom * PI) * special::gamma(freedom / 2.0))
}

fn inverse_student(freedom: f64, probability: f64) -> f64 {
    if freedom.is_nan() || probability.is_nan() {
        return f64::NAN;
    }
    special::TDistribution::new(freedom)
        .and_then(|distribution| distribution.inverse_cumulative_probability(probability))
        .unwrap_or(f64::NAN)
}

/// `AlgoRealDistribution2Params` with the library's F distribution, whose
/// density the reference overrides to 0 below x = 0: undefined for
/// non-positive degrees of freedom or where the library throws.
fn fisher(numerator: f64, denominator: f64, x: f64, cumulative: bool) -> f64 {
    if numerator.is_nan() || denominator.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let Some(distribution) = special::FDistribution::new(numerator, denominator) else {
        return f64::NAN;
    };
    if cumulative {
        distribution.cumulative_probability(x).unwrap_or(f64::NAN)
    } else if x < 0.0 {
        0.0
    } else {
        distribution.density(x)
    }
}

/// The function form evaluates `AlgoFDistributionDF`'s expression tree
/// without guards: `I(d1/2, d2/2, x d1 / (x d1 + d2))` or
/// `(x d1)^(d1/2) d2^(d2/2) / ((x d1 + d2)^(d1/2 + d2/2) x B(d1/2, d2/2))`,
/// and 0 below x = 0.
fn fisher_function(numerator: f64, denominator: f64, x: f64, cumulative: bool) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let (half_numerator, half_denominator) = (numerator / 2.0, denominator / 2.0);
    let product = x * numerator;
    let sum = product + denominator;
    if cumulative {
        return special::beta_incomplete_regularized(
            half_numerator,
            half_denominator,
            product / sum,
        );
    }
    // `Operation.BETA` calls the beta function of its right operand.
    let beta = special::beta(half_denominator, half_numerator);
    function_power(product, half_numerator) * function_power(denominator, half_denominator)
        / (function_power(sum, half_numerator + half_denominator) * x * beta)
}

fn inverse_fisher(numerator: f64, denominator: f64, probability: f64) -> f64 {
    if numerator.is_nan() || denominator.is_nan() || probability.is_nan() {
        return f64::NAN;
    }
    special::FDistribution::new(numerator, denominator)
        .and_then(|distribution| distribution.inverse_cumulative_probability(probability))
        .unwrap_or(f64::NAN)
}

/// A power in a function form's expression tree, as `MyDouble` evaluates it.
fn function_power(base: f64, exponent: f64) -> f64 {
    if math::is_euler(base) {
        exponent.exp()
    } else {
        math::my_pow(base, exponent)
    }
}

/// `AlgoErlang` computes without guards on the shape or the rate: 0 below
/// x = 0, otherwise `gamma(k, l x) / (k - 1)!` or
/// `l^k x^(k-1) e^(-l x) / (k - 1)!`, with whatever these give.
fn erlang(shape: f64, rate: f64, x: f64, cumulative: bool) -> f64 {
    if shape.is_nan() || rate.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        return 0.0;
    }
    if cumulative {
        return special::gamma_incomplete(shape, rate * x) / math::factorial(shape - 1.0);
    }
    math::java_pow(rate, shape) * math::java_pow(x, shape - 1.0) * (-rate * x).exp()
        / math::factorial(shape - 1.0)
}

/// The function form evaluates the reference's expression tree:
/// `gamma(k, l x) / (k - 1)!` or `e^(-(l x)) (x^(k-1) l^k) / (k - 1)!`, and
/// 0 below x = 0.
fn erlang_function(shape: f64, rate: f64, x: f64, cumulative: bool) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let product = rate * x;
    if cumulative {
        return special::gamma_incomplete(shape, product) / math::factorial(shape - 1.0);
    }
    (-product).exp() * (function_power(x, shape - 1.0) * function_power(rate, shape))
        / math::factorial(shape - 1.0)
}

fn inverse_gamma(shape: f64, scale: f64, probability: f64) -> f64 {
    if shape.is_nan() || scale.is_nan() || probability.is_nan() {
        return f64::NAN;
    }
    special::GammaDistribution::new(shape, scale)
        .and_then(|distribution| distribution.inverse_cumulative_probability(probability))
        .unwrap_or(f64::NAN)
}

/// The inverse error function of the reference's math library, a piecewise
/// polynomial in `-ln((1 - x)(1 + x))` (Giles 2010).
/// Translated from Apache Commons Math `Erf.erfInv` (Apache License 2.0,
/// see NOTICE), which the reference uses for the log-normal and normal
/// quantiles.
pub(crate) fn erf_inv(x: f64) -> f64 {
    const CENTRAL: [f64; 23] = [
        -3.64441206401782E-21,
        -1.6850591381820166E-19,
        1.28584807152564E-18,
        1.1157877678025181E-17,
        -1.333171662854621E-16,
        2.0972767875968562E-17,
        6.637638134358324E-15,
        -4.054566272975207E-14,
        -8.151934197605472E-14,
        2.6335093153082323E-12,
        -1.2975133253453532E-11,
        -5.415412054294628E-11,
        1.0512122733215323E-9,
        -4.112633980346984E-9,
        -2.9070369957882005E-8,
        4.2347877827932404E-7,
        -1.3654692000834679E-6,
        -1.3882523362786469E-5,
        1.8673420803405714E-4,
        -7.40702534166267E-4,
        -0.006033670871430149,
        0.24015818242558962,
        1.6536545626831027,
    ];
    const MIDDLE: [f64; 19] = [
        2.2137376921775787E-9,
        9.075656193888539E-8,
        -2.7517406297064545E-7,
        1.8239629214389228E-8,
        1.5027403968909828E-6,
        -4.013867526981546E-6,
        2.9234449089955446E-6,
        1.2475304481671779E-5,
        -4.7318229009055734E-5,
        6.828485145957318E-5,
        2.4031110387097894E-5,
        -3.550375203628475E-4,
        9.532893797373805E-4,
        -0.0016882755560235047,
        0.002491442096107851,
        -0.003751208507569241,
        0.005370914553590064,
        1.0052589676941592,
        3.0838856104922208,
    ];
    const TAIL: [f64; 17] = [
        -2.7109920616438573E-11,
        -2.555641816996525E-10,
        1.5076572693500548E-9,
        -3.789465440126737E-9,
        7.61570120807834E-9,
        -1.496002662714924E-8,
        2.914795345090108E-8,
        -6.771199775845234E-8,
        2.2900482228026655E-7,
        -9.9298272942317E-7,
        4.526062597223154E-6,
        -1.968177810553167E-5,
        7.599527703001776E-5,
        -2.1503011930044477E-4,
        -1.3871931833623122E-4,
        1.0103004648645344,
        4.849906401408584,
    ];
    let horner = |coefficients: &[f64], w: f64| {
        coefficients[1..]
            .iter()
            .fold(coefficients[0], |p, &c| c + p * w)
    };
    // Keep the factored form; 1 - x² rounds badly near either end.
    let w = -libm::log((1.0 - x) * (1.0 + x));
    let p = if w < 6.25 {
        horner(&CENTRAL, w - 3.125)
    } else if w < 16.0 {
        horner(&MIDDLE, w.sqrt() - 3.25)
    } else if !w.is_infinite() {
        horner(&TAIL, w.sqrt() - 5.0)
    } else {
        f64::INFINITY
    };
    p * x
}

fn cdf(mean: f64, deviation: f64, x: f64) -> f64 {
    libm::erfc(-(x - mean) / (deviation * SQRT_2)) * 0.5
}

fn inverse(mean: f64, deviation: f64, probability: f64) -> f64 {
    // The reference evaluates the quantile of the centered probability.
    // Round it before reflection, including its saturation at either end.
    let centered = 2.0 * probability - 1.0;
    if centered == 0.0 {
        return mean + deviation * 0.0;
    }
    let tail = (1.0 - centered.abs()) * 0.5;
    if tail == 0.0 {
        return mean + deviation * f64::INFINITY.copysign(centered);
    }
    // Near the median, compare erf directly to avoid rounding away the
    // deviation from 0.5. Use the complementary tail farther out.
    let magnitude = centered.abs();
    let central = magnitude <= 0.5;
    let (mut lo, mut hi) = (0.0, if central { 2.0 * magnitude } else { 40.0 });
    for _ in 0..QUANTILE_STEPS {
        let mid = (lo + hi) * 0.5;
        let below = if central {
            libm::erf(mid * FRAC_1_SQRT_2) < magnitude
        } else {
            cdf(0.0, 1.0, -mid) > tail
        };
        if below {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    mean + deviation * ((lo + hi) * 0.5).copysign(centered)
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_normal_text_brackets_a_compound_deviation_before_squaring() {
        let c = crate::script::load(
            "m = 1\ns = 2\nq = LogNormal(m,s+1,x,false)\nt = FormulaText(q,false)\nu = Text(q,false)",
        )
        .unwrap();
        let text = |label| c.text(c.id(label).unwrap()).unwrap().to_owned();
        assert!(
            text("t").contains(r"\left(s + 1 \right)^{2}"),
            "{}",
            text("t")
        );
        assert!(text("u").contains("(s + 1)²"), "{}", text("u"));
        let c = crate::script::load(
            "q = LogNormal(1,-3,x,false)\nt = FormulaText(q,false)\nu = Text(q,false)",
        )
        .unwrap();
        let text = |label| c.text(c.id(label).unwrap()).unwrap().to_owned();
        assert!(text("t").contains(r"\left(-3 \right)^{2}"), "{}", text("t"));
        assert!(text("u").contains("(-3)²"), "{}", text("u"));
    }

    #[test]
    fn only_the_distribution_function_slot_accepts_a_free_variable() {
        for source in [
            "f = Normal(0,1,x+1)",
            "f = Normal(x,1,x)",
            "f = Normal(0,1,1, x > 0)",
            "f = InverseNormal(0,1,x)",
            "f = Exponential(2,x+1)",
            "f = Exponential(x,x)",
            "f = Exponential(2,1,x>0)",
            "f = Exponential(2,1,3)",
            "f = InverseExponential(2,x)",
            "f = Cauchy(0,1,x+1)",
            "f = Cauchy(0,x,x)",
            "f = Cauchy(0,1,2,3)",
            "f = InverseCauchy(0,1,x)",
            "f = Logistic(0,1,x+1)",
            "f = Logistic(0,x,x)",
            "f = Logistic(0,1,2,3)",
            "f = Logistic(0,1,x,2)",
            "f = InverseLogistic(0,1,x)",
            "f = LogNormal(0,1,x+1)",
            "f = LogNormal(0,x,x)",
            "f = LogNormal(x,1,x)",
            "f = LogNormal(0,1,2,3)",
            "f = LogNormal(0,1,x,2)",
            "f = InverseLogNormal(0,1,x)",
            "f = Weibull(2,1,x+1)",
            "f = Weibull(2,x,x)",
            "f = Weibull(x,1,x)",
            "f = Weibull(2,1,2,3)",
            "f = Weibull(2,1,x,2)",
            "f = InverseWeibull(2,1,x)",
            "f = Gamma(2,1,x+1)",
            "f = Gamma(2,x,x)",
            "f = Gamma(x,1,x)",
            "f = Gamma(2,1,2,3)",
            "f = Gamma(2,1,x,2)",
            "f = InverseGamma(2,1,x)",
            "f = ChiSquared(2,x+1)",
            "f = ChiSquared(x,x)",
            "f = ChiSquared(2,1,x>0)",
            "f = ChiSquared(2,1,3)",
            "f = ChiSquared(2,x,2)",
            "f = ChiSquared(2,1,2,true)",
            "f = InverseChiSquared(2,x)",
            "f = InverseChiSquared(2,1,0.5)",
            "f = TDistribution(2,x+1)",
            "f = TDistribution(x,x)",
            "f = TDistribution(2,1,x>0)",
            "f = TDistribution(2,1,3)",
            "f = TDistribution(2,x,2)",
            "f = TDistribution(2,1,2,true)",
            "f = InverseTDistribution(2,x)",
            "f = InverseTDistribution(x,0.5)",
            "f = InverseTDistribution(2,1,0.5)",
            "f = FDistribution(2,3,x+1)",
            "f = FDistribution(x,3,x)",
            "f = FDistribution(2,x,x)",
            "f = FDistribution(2,3,1,x>0)",
            "f = FDistribution(2,3,1,3)",
            "f = FDistribution(2,3,x,2)",
            "f = FDistribution(2,3,1,2,true)",
            "f = InverseFDistribution(2,3,x)",
            "f = InverseFDistribution(x,3,0.5)",
            "f = InverseFDistribution(2,x,0.5)",
            "f = InverseFDistribution(2,3,1,0.5)",
            "f = Erlang(2,1,x+1)",
            "f = Erlang(x,1,x)",
            "f = Erlang(2,x,x)",
            "f = Erlang(2,1,x>0)",
            "f = Erlang(2,1,2,3)",
            "f = Erlang(2,1,x,2)",
            "f = Erlang(2,x)",
            "f = Erlang(2,1,2,true,1)",
            "f = InverseErlang(2,1,0.5)",
        ] {
            assert!(crate::script::load(source).is_err(), "{source}");
        }
    }

    use crate::kernel::{Construction, Def, Id, Value};

    fn number(c: &Construction, label: &str) -> f64 {
        match c.value(c.id(label).unwrap()) {
            Value::Number(v) => v,
            _ => f64::NAN,
        }
    }

    fn weibull() -> (Construction, [Id; 3]) {
        let c = crate::script::load(
            "k = 2\nl = 3\nt = 1\np = 0.5\na = Weibull(k,l,t)\nq = InverseWeibull(k,l,p)",
        )
        .unwrap();
        let ids = ["l", "t", "a"].map(|label| c.id(label).unwrap());
        (c, ids)
    }

    #[test]
    fn a_compute_after_a_refused_build_shows_the_kept_distribution() {
        let (mut c, [l, t, _]) = weibull();
        let (before, quantile) = (number(&c, "a"), number(&c, "q"));
        c.set_number(l, -1.0).unwrap();
        assert!(number(&c, "a").is_nan() && number(&c, "q").is_nan());
        // The same value again computes the cascade again.
        c.set_number(l, -1.0).unwrap();
        assert_eq!((number(&c, "a"), number(&c, "q")), (before, quantile));
        c.set_number(t, 2.0).unwrap();
        assert_eq!(number(&c, "a"), super::weibull(2.0, 3.0, 2.0, true));
        // Another refused value forgets nothing but shows nothing either.
        c.set_number(l, 0.0).unwrap();
        assert!(number(&c, "a").is_nan());
        c.set_number(t, 1.0).unwrap();
        assert_eq!(number(&c, "a"), before);
    }

    #[test]
    fn evaluating_a_tree_again_does_not_compute_its_distribution_again() {
        let (mut c, [l, t, a]) = weibull();
        c.set_number(l, -1.0).unwrap();
        let Def::Expr(d) = c.def(a) else {
            panic!("an expression");
        };
        for _ in 0..3 {
            assert!(
                matches!(crate::expr::evaluate(&c, d).raw, crate::expr::Raw::Num(v) if v.is_nan())
            );
            assert!(crate::expr::update(&mut c, a, d).0 == Value::Undefined);
        }
        assert!(number(&c, "a").is_nan());
        c.set_number(t, 2.0).unwrap();
        assert_eq!(number(&c, "a"), super::weibull(2.0, 3.0, 2.0, true));
    }

    #[test]
    fn a_reset_gives_the_commands_new_algorithms() {
        let (mut c, [l, t, _]) = weibull();
        c.set_number(l, -1.0).unwrap();
        assert!(c.reset_distribution_caches());
        c.set_number(t, 2.0).unwrap();
        assert!(number(&c, "a").is_nan());
        assert!(!c.reset_distribution_caches());
    }

    #[test]
    fn gamma_quantiles_stay_inside_the_evaluation_work() {
        use crate::expr::{work_done, MAX_EVALUATION_WORK};
        for script in [
            "l = Sequence(InverseGamma(10^8,1,0.3+i/10000),i,1,20000)",
            "l = Sequence(Gamma(10^8,1,10^8-i),i,1,20000)",
            "l = Sequence(InverseChiSquared(2*10^8,0.3+i/100000),i,1,20000)",
        ] {
            let before = work_done();
            let c = crate::script::load(script).unwrap();
            let work = work_done() - before;
            assert!(!c.value(c.id("l").unwrap()).is_defined(), "{script}");
            assert!(work > MAX_EVALUATION_WORK / 2, "{script}: {work}");
            assert!(work <= 2 * MAX_EVALUATION_WORK + 1000, "{script}: {work}");
        }
        // The continued fraction counts too.
        let before = work_done();
        crate::script::load("p = Gamma(10^8,1,10^8+100)").unwrap();
        let work = work_done() - before;
        assert!(work > 1000, "{work}");
        // A single quantile needs a small part of the allowance.
        let before = work_done();
        let c = crate::script::load("q = InverseGamma(10^8,1,0.3)").unwrap();
        assert!(c.value(c.id("q").unwrap()).is_defined());
        assert!(work_done() - before < MAX_EVALUATION_WORK / 8);
    }

    fn id(c: &Construction, label: &str) -> Id {
        c.id(label).unwrap()
    }

    fn undefined(c: &Construction, label: &str) -> bool {
        !c.value(id(c, label)).is_defined()
    }

    #[test]
    fn a_point_moved_to_its_own_coordinates_shows_the_kept_distribution() {
        let mut c = crate::script::load(
            "k = 2\nl = 3\nA = (1, 2)\nu = (3, 4)\na = Weibull(k,l,x(A))\
             \nb = Weibull(k,l,y(u),false)\nq = InverseWeibull(k,l,0.5)",
        )
        .unwrap();
        let kept = [number(&c, "a"), number(&c, "b")];
        c.set_number(id(&c, "l"), -1.0).unwrap();
        assert!(["a", "b", "q"].iter().all(|&label| undefined(&c, label)));
        // `GeoPoint.setCoords` runs the cascade for the coordinates the
        // point has; only the commands below the moved object compute.
        assert_eq!(c.move_point(id(&c, "A"), 1.0, 2.0).unwrap(), 1);
        assert_eq!(number(&c, "a"), kept[0]);
        assert!(undefined(&c, "b") && undefined(&c, "q"));
        assert_eq!(c.move_point(id(&c, "u"), 3.0, 4.0).unwrap(), 1);
        assert_eq!(number(&c, "b"), kept[1]);
        assert!(undefined(&c, "q"), "not below a moved object");
    }

    #[test]
    fn a_batch_move_runs_the_cascade_of_the_points_that_stayed() {
        let mut c = crate::script::load(
            "k = 2\nl = 3\nA = (1, 2)\nB = (3, 4)\na = Weibull(k,l,x(A))\nd = x(B) + 1",
        )
        .unwrap();
        let kept = number(&c, "a");
        c.set_number(id(&c, "l"), -1.0).unwrap();
        c.move_points(&[(id(&c, "A"), 1.0, 2.0), (id(&c, "B"), 5.0, 6.0)])
            .unwrap();
        assert_eq!(number(&c, "a"), kept);
        assert_eq!(number(&c, "d"), 6.0);
    }

    #[test]
    fn an_unchanged_move_recomputes_nothing_without_an_armed_command() {
        let mut c = crate::script::load(
            "A = (1, 2)\na = Weibull(2,3,x(A))\nb = a + 1\ns = -1\nu = Weibull(2,s,x(A))",
        )
        .unwrap();
        let (point, s) = (id(&c, "A"), id(&c, "s"));
        let before = [number(&c, "a"), number(&c, "b")];
        // A command whose every build was refused keeps nothing to show.
        assert!(undefined(&c, "u"));
        assert_eq!(c.move_point(point, 1.0, 2.0).unwrap(), 0);
        assert_eq!([number(&c, "a"), number(&c, "b")], before);

        c.set_number(s, 3.0).unwrap();
        let shown = number(&c, "u");
        c.set_number(s, -1.0).unwrap();
        assert_eq!(c.move_point(point, 1.0, 2.0).unwrap(), 1);
        assert_eq!(number(&c, "u"), shown);

        // Once a valid parameter built a distribution again nothing is armed.
        c.set_number(s, 4.0).unwrap();
        assert_eq!(c.move_point(point, 1.0, 2.0).unwrap(), 0);
    }

    #[test]
    fn an_object_redefined_with_its_definition_keeps_its_distribution() {
        let mut c = crate::script::load(
            "k = 2\nl = 3\nt = 1\na = Weibull(k,l,t)\nb = a + 1\nu = Weibull(k,l,t) + 1",
        )
        .unwrap();
        let shown = number(&c, "a");
        c.set_number(id(&c, "l"), -1.0).unwrap();
        // `Construction.replace` computes the algorithm of the redefined
        // object and its cascade, not the helper algorithms it reads.
        crate::script::exec(&mut c, "a = Weibull(k,l,t)").unwrap();
        assert_eq!(number(&c, "a"), shown);
        assert_eq!(number(&c, "b"), shown + 1.0);
        assert!(undefined(&c, "u"));
        // The helper keeps its distribution for the next change of its input.
        c.set_number(id(&c, "t"), 2.0).unwrap();
        assert_eq!(number(&c, "u"), super::weibull(2.0, 3.0, 2.0, true) + 1.0);
        // A changed definition makes a new algorithm.
        crate::script::exec(&mut c, "u = Weibull(k,l,t) + 2").unwrap();
        assert!(undefined(&c, "u"));
        c.set_number(id(&c, "t"), 3.0).unwrap();
        assert!(undefined(&c, "u"));
    }

    #[test]
    fn a_distribution_command_in_an_untaken_branch_keeps_its_distribution() {
        let mut c = crate::script::load(
            "c = false\nk = 2\nl = 3\nt = 1\na = If(c, Weibull(k,l,t), 0)\
             \nb = If(c, Weibull(k,l,t) + 1, 0)",
        )
        .unwrap();
        let kept = super::weibull(2.0, 3.0, 2.0, true);
        c.set_number(id(&c, "l"), -1.0).unwrap();
        assert_eq!((number(&c, "a"), number(&c, "b")), (0.0, 0.0));
        c.set_number(id(&c, "t"), 2.0).unwrap();
        assert_eq!((number(&c, "a"), number(&c, "b")), (0.0, 0.0));
        // The helper algorithms of the branch computed with their inputs.
        crate::script::exec(&mut c, "c = true").unwrap();
        assert_eq!((number(&c, "a"), number(&c, "b")), (kept, kept + 1.0));
    }

    #[test]
    fn an_armed_sweep_visits_only_what_the_armed_command_reads() {
        fn sweep(unrelated: usize, armed_reads: &str, same: bool) -> (u64, usize) {
            let mut script = format!(
                "k = 2\nl = 3\nA = (1, 2)\na = Weibull(k,l,{armed_reads})\nM = (x(A) + 1, 1)"
            );
            for i in 0..unrelated {
                script.push_str(&format!("\nv{i} = {i} + x(M)"));
            }
            let mut c = crate::script::load(&script).unwrap();
            c.set_number(id(&c, "l"), -1.0).unwrap();
            let before = crate::kernel::ARMED_VISITS.with(std::cell::Cell::get);
            let to = if same { (1.0, 2.0) } else { (3.0, 2.0) };
            let recomputed = c.move_point(id(&c, "A"), to.0, to.1).unwrap();
            (
                crate::kernel::ARMED_VISITS.with(std::cell::Cell::get) - before,
                recomputed,
            )
        }
        for (armed_reads, extra) in [("1", 0), ("x(A)", 1)] {
            // The same coordinates: only an armed command below the point computes.
            let (few, computed) = sweep(20, armed_reads, true);
            assert_eq!(computed, extra, "{armed_reads}, same");
            let (many, _) = sweep(2000, armed_reads, true);
            assert_eq!(
                few, many,
                "{armed_reads}, same: the sweep looks at the unrelated objects"
            );
            assert!(many <= 8, "{armed_reads}, same: {many} visits");
            // A real move computes what reads the point, as ever.
            let (few, computed) = sweep(20, armed_reads, false);
            assert_eq!(computed, 21 + extra, "{armed_reads}, moved");
            let (many, _) = sweep(2000, armed_reads, false);
            assert_eq!(
                few, many,
                "{armed_reads}, moved: the sweep looks at the unrelated objects"
            );
            assert!(many <= 8, "{armed_reads}, moved: {many} visits");
        }
    }
}
