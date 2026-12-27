// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/parser/function/ParserFunctionsFactory.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Names of the built-in functions.

use super::{commands, Bin, Un};

/// Whether `name` is a built-in function of any number of arguments.
pub(crate) fn builtin_name(name: &str) -> bool {
    unary_builtin(name).is_some() || binary_builtin(name).is_some() || ternary(name).is_some()
}

/// Built-in functions, the coordinate functions `x` and `y`, and the two
/// spellings of `nroot`, the operation `Operation.NROOT` that `commands`
/// reads.
pub(crate) fn is_builtin(name: &str) -> bool {
    builtin_name(name)
        || name == "x"
        || name == "y"
        // `random()`, the function of no argument
        || matches!(name, "nroot" | "NRoot" | "random")
}

/// One-argument functions of `ParserFunctionsFactory`.
pub(crate) fn unary_builtin(name: &str) -> Option<Un> {
    Some(match name {
        "sin" => Un::Sin,
        "cos" => Un::Cos,
        "tan" => Un::Tan,
        "csc" | "cosec" => Un::Csc,
        "sec" => Un::Sec,
        "cot" | "cotan" => Un::Cot,
        "sinh" => Un::Sinh,
        "cosh" => Un::Cosh,
        "tanh" => Un::Tanh,
        "csch" | "cosech" => Un::Csch,
        "sech" => Un::Sech,
        "coth" | "cotanh" => Un::Coth,
        "asin" | "arcsin" => Un::Asin,
        // the inverse functions that give an angle (`sin^-1`)
        "asind" | "arcsind" => Un::AsinD,
        "acos" | "arccos" => Un::Acos,
        "acosd" | "arccosd" => Un::AcosD,
        "atan" | "arctan" => Un::Atan,
        "atand" | "arctand" => Un::AtanD,
        "asinh" | "arsinh" | "arcsinh" => Un::Asinh,
        "acosh" | "arcosh" | "arccosh" => Un::Acosh,
        "atanh" | "artanh" | "arctanh" => Un::Atanh,
        "sqrt" => Un::Sqrt,
        "cbrt" => Un::Cbrt,
        "abs" => Un::Abs,
        "sgn" | "sign" => Un::Sgn,
        "fractionalPart" | "fractionalpart" => Un::FractionalPart,
        "floor" => Un::Floor,
        "ceil" => Un::Ceil,
        "round" => Un::Round,
        "exp" => Un::Exp,
        "ln" => Un::Ln,
        "log" | "lg" | "log10" => Un::Log10,
        "ld" | "log2" => Un::Log2,
        "gamma" => Un::Gamma,
        "erf" => Un::Erf,
        "psi" => Un::Psi,
        "zeta" => Un::Zeta,
        "LambertW" => Un::LambertW,
        "Dirac" => Un::Dirac,
        "Heaviside" => Un::Heaviside,
        "cosIntegral" => Un::Ci,
        "sinIntegral" => Un::Si,
        "expIntegral" => Un::Ei,
        // the functions of a complex number
        "real" => Un::Real,
        "imaginary" => Un::Imaginary,
        "conjugate" => Un::Conjugate,
        "arg" => Un::Arg,
        "alt" => Un::Alt,
        _ => return None,
    })
}

/// Two-argument functions of `ParserFunctionsFactory`, and the commands of
/// two numbers that expressions support.
pub(crate) fn binary_builtin(name: &str) -> Option<Bin> {
    Some(match name {
        "atan2" | "arctan2" => Bin::Atan2,
        // `atan2` that gives an angle
        "atan2d" | "arctan2d" => Bin::Atan2D,
        "log" | "ln" => Bin::LogB,
        "round" => Bin::Round2,
        "polygamma" => Bin::Polygamma,
        "gamma" => Bin::GammaIncomplete,
        "LambertW" => Bin::LambertW,
        "gammaRegularized" => Bin::GammaRegularized,
        "beta" => Bin::Beta,
        // commands of two numbers, computed in place
        _ => return commands::binary_command(name),
    })
}

/// The three-argument functions of `ParserFunctionsFactory`: whether the
/// name is the regularized incomplete beta function (`betaRegularized`,
/// `ibeta`) or the incomplete one (`beta`); `None` for any other name.
pub(crate) fn ternary(name: &str) -> Option<bool> {
    match name {
        "beta" => Some(false),
        "betaRegularized" | "ibeta" => Some(true),
        _ => None,
    }
}
