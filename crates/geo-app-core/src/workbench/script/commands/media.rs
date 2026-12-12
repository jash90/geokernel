// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdPlaySound.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdReadText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdStartRecord.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetSeed.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Media commands, recording spreadsheet traces, and seeding random values.

use super::{argument_error, count_error, Command};
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::Kind;

pub(crate) const PLAY_SOUND: Command = Command {
    name: "PlaySound",
    run: play_sound,
};

/// The desktop screen reader only writes to its optional diagnostic log.
pub(crate) const READ_TEXT: Command = Command {
    name: "ReadText",
    run: |w, args| {
        let [text] = args else {
            return Err(count_error("ReadText", "1"));
        };
        let value = w.read(text)?;
        match value.text(&w.construction) {
            Some(_) => Ok(()),
            None => Err(argument_error(text)),
        }
    },
};

/// `TraceManager.pauseAllTraces`: the traces to the spreadsheet go on or
/// wait.
pub(crate) const START_RECORD: Command = Command {
    name: "StartRecord",
    run: |w, args| {
        let record = match args {
            [] => true,
            [record] => w.boolean_argument(record)?,
            _ => return Err(count_error("StartRecord", "0 or 1")),
        };
        w.script_pause_traces(!record);
        Ok(())
    },
};

/// The seed of the numbers random sliders take; as in the reference it is no
/// part of the document and no undo step.
pub(crate) const SET_SEED: Command = Command {
    name: "SetSeed",
    run: |w, args| {
        let [seed] = args else {
            return Err(count_error("SetSeed", "1"));
        };
        let seed = w.number_argument(seed)?;
        w.construction.set_random_seed(seed as i32);
        Ok(())
    },
};

/// What a parameter of `PlaySound` takes.
#[derive(Clone, Copy)]
enum Parameter {
    Number,
    Text,
    Boolean,
    Function,
}

impl Parameter {
    fn takes(self, w: &Workbench, arg: &Arg) -> bool {
        let c = &w.construction;
        match self {
            Self::Number => arg.number(c).is_some(),
            Self::Text => arg.text(c).is_some(),
            Self::Boolean => arg.boolean(c).is_some(),
            Self::Function => match arg {
                Arg::Object(id) => c.kind(*id) == Kind::Function,
                Arg::Unnamed(kind) => *kind == Kind::Function,
                _ => false,
            },
        }
    }
}

fn play_sound(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    use Parameter::{Boolean, Function, Number, Text};
    let forms: &[&[Parameter]] = match args.len() {
        1 => &[&[Text], &[Boolean]],
        2 => &[&[Number, Number], &[Text, Number]],
        3 => &[&[Number, Number, Number], &[Function, Number, Number]],
        5 => &[&[Function, Number, Number, Number, Number]],
        _ => return Err(count_error("PlaySound", "1, 2, 3 or 5")),
    };
    let read: Vec<Arg> = args
        .iter()
        .map(|text| w.read(text))
        .collect::<Result<_, _>>()?;
    let mut bad = 0;
    for form in forms {
        match form.iter().zip(&read).position(|(p, arg)| !p.takes(w, arg)) {
            None => return Ok(()),
            Some(at) => bad = at,
        }
    }
    Err(argument_error(args[bad]))
}
