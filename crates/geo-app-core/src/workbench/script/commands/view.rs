// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdZoomIn.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdZoomOut.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdPan.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdCenterView.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetAxesRatio.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdShowAxesOrGrid.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetActiveView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The commands that change a graphics view, the active one but for those
//! that name theirs. The 3D view has no drawing here.

use super::{argument_error, count_error, Command};
use crate::view::Bounds;
use crate::views::ViewId;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::Kind;

/// `Kernel.STANDARD_PRECISION`.
const PRECISION: f64 = 1e-8;

pub(crate) const ZOOM_IN: Command = Command {
    name: "ZoomIn",
    run: zoom_in,
};

pub(crate) const ZOOM_OUT: Command = Command {
    name: "ZoomOut",
    run: zoom_out,
};

pub(crate) const PAN: Command = Command {
    name: "Pan",
    run: pan,
};

pub(crate) const CENTER_VIEW: Command = Command {
    name: "CenterView",
    run: center_view,
};

pub(crate) const SET_AXES_RATIO: Command = Command {
    name: "SetAxesRatio",
    run: set_axes_ratio,
};

pub(crate) const SHOW_AXES: Command = Command {
    name: "ShowAxes",
    run: |w, args| {
        if let Some((view, axes)) = shown("ShowAxes", w, args)? {
            w.with_view(view, |w| w.set_script_axes(axes));
        }
        Ok(())
    },
};

pub(crate) const SHOW_GRID: Command = Command {
    name: "ShowGrid",
    run: |w, args| {
        if let Some((view, grid)) = shown("ShowGrid", w, args)? {
            w.with_view(view, |w| {
                let decor = crate::app::Decor { grid, ..w.decor() };
                w.set_script_decor(decor);
            });
        }
        Ok(())
    },
};

pub(crate) const SET_ACTIVE_VIEW: Command = Command {
    name: "SetActiveView",
    run: set_active_view,
};

pub(crate) const SET_PERSPECTIVE: Command = Command {
    name: "SetPerspective",
    run: set_perspective,
};

/// The arguments, all read before any is checked (`resArgs`).
fn read_all(w: &mut Workbench, args: &[&str]) -> Result<Vec<Arg>, String> {
    args.iter().map(|text| w.read(text)).collect()
}

/// The numbers of arguments that are number objects (`isGeoNumeric`).
fn numerics(w: &Workbench, args: &[&str], read: &[Arg]) -> Result<Vec<f64>, String> {
    args.iter()
        .zip(read)
        .map(|(text, arg)| {
            arg.number(&w.construction)
                .ok_or_else(|| argument_error(text))
        })
        .collect()
}

/// The coordinates of a point argument (`isGeoPoint`).
fn point(w: &Workbench, text: &str, arg: &Arg) -> Result<(f64, f64), String> {
    match arg {
        Arg::Object(id) if w.construction.kind(*id) == Kind::Point => Ok(arg
            .coordinates(&w.construction)
            .unwrap_or((f64::NAN, f64::NAN))),
        Arg::Point(x, y) => Ok((*x, *y)),
        _ => Err(argument_error(text)),
    }
}

fn zoom_in(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    match args {
        [] => {
            w.show_standard_view();
            Ok(())
        }
        [_] | [_, _] => zoom(w, args, |factor| factor),
        [_, _, _, _] => {
            let read = read_all(w, args)?;
            let bounds = finite(w, args, &read)?;
            w.show_script_bounds(
                args.try_into().expect("four bounds"),
                Bounds {
                    xmin: bounds[0],
                    ymin: bounds[1],
                    xmax: bounds[2],
                    ymax: bounds[3],
                },
            );
            Ok(())
        }
        // The bounds of the 3D view, which has no drawing.
        [_, _, _, _, _, _] => {
            let read = read_all(w, args)?;
            for (text, arg) in args.iter().zip(&read) {
                let value = w.number_value(arg);
                if !value.is_some_and(f64::is_finite) {
                    return Err(argument_error(text));
                }
            }
            Ok(())
        }
        _ => Err(count_error("ZoomIn", "0, 1, 2, 4 or 6")),
    }
}

fn zoom_out(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    match args {
        [_] | [_, _] => zoom(w, args, |factor| 1.0 / factor),
        _ => Err(count_error("ZoomOut", "1 or 2")),
    }
}

/// A zoom by a factor about the middle of the view, or about a point.
fn zoom(w: &mut Workbench, args: &[&str], factor: fn(f64) -> f64) -> Result<(), String> {
    let read = read_all(w, args)?;
    let number = read[0]
        .number(&w.construction)
        .ok_or_else(|| argument_error(args[0]))?;
    let zero = |number: f64| number.abs() < PRECISION;
    if let Some(center) = read.get(1) {
        let center = point(w, args[1], center)?;
        // `zoomIn2` looks at the factor itself, also for `ZoomOut`.
        if !zero(factor(number)) {
            w.zoom_about(factor(number), center);
        }
    } else if zero(number) {
        return Err(argument_error(args[0]));
    } else {
        w.zoom_middle(factor(number));
    }
    Ok(())
}

fn finite(w: &Workbench, args: &[&str], read: &[Arg]) -> Result<Vec<f64>, String> {
    let numbers = numerics(w, args, read)?;
    match numbers.iter().position(|number| !number.is_finite()) {
        Some(bad) => Err(argument_error(args[bad])),
        None => Ok(numbers),
    }
}

fn pan(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    if !matches!(args.len(), 2 | 3) {
        return Err(count_error("Pan", "2 or 3"));
    }
    let read = read_all(w, args)?;
    let numbers = numerics(w, args, &read)?;
    // Java's `(int)`; the third coordinate moves the 3D view only.
    w.pan_view(numbers[0] as i32, (numbers[1] as i32).wrapping_neg());
    Ok(())
}

fn center_view(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target] = args else {
        return Err(count_error("CenterView", "1"));
    };
    let read = w.read(target)?;
    let center = point(w, target, &read)?;
    w.center_view(center);
    Ok(())
}

fn set_axes_ratio(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    if !matches!(args.len(), 2 | 3) {
        return Err(count_error("SetAxesRatio", "2 or 3"));
    }
    let read = read_all(w, args)?;
    let numbers = numerics(w, args, &read)?;
    w.zoom_axes_ratio(numbers[0], numbers[1]);
    Ok(())
}

/// The view and the argument of `ShowAxes` and `ShowGrid`; `None` is a view
/// that has no drawing.
fn shown(
    command: &str,
    w: &mut Workbench,
    args: &[&str],
) -> Result<Option<(ViewId, bool)>, String> {
    let active = w.active_view();
    match args {
        [] => Ok(Some((active, true))),
        [value] => Ok(Some((active, w.boolean_argument(value)?))),
        [view, value] => {
            let view = w.number_argument(view)?;
            let value = w.boolean_argument(value)?;
            Ok(match view as i32 {
                1 => Some((ViewId::First, value)),
                2 => Some((ViewId::Second, value)),
                _ => None,
            })
        }
        _ => Err(count_error(command, "0, 1 or 2")),
    }
}

/// A view that is not shown cannot be the active one.
fn set_active_view(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [view] = args else {
        return Err(count_error("SetActiveView", "1"));
    };
    let read = w.read(view)?;
    let asked = if let Some(number) = read.number(&w.construction) {
        match number as i32 {
            1 => ViewId::First,
            2 => ViewId::Second,
            -1 => return Err("there is no such view".to_owned()),
            _ => return Ok(()),
        }
    } else {
        match read.text(&w.construction).as_deref() {
            Some("G") => ViewId::First,
            Some("D") => ViewId::Second,
            Some("T" | "S" | "A" | "C") => {
                return Err("this view has no commands of its own".into())
            }
            Some(_) => return Ok(()),
            None => return Err(argument_error(view)),
        }
    };
    if w.set_active_view(asked) || asked == ViewId::First {
        Ok(())
    } else {
        Err("there is no such view".to_owned())
    }
}

fn set_perspective(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [code] = args else {
        return Err(count_error("SetPerspective", "1"));
    };
    let read = w.read(code)?;
    if let Some(number) = read.number(&w.construction) {
        return w.set_perspective(&number.to_string());
    }
    match read.text(&w.construction) {
        Some(text) => w.set_perspective(&text),
        None => Err(argument_error(code)),
    }
}
