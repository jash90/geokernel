// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoTurtle.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoTurtle.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/DrawTurtle.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The turtle: a point that keeps the commands it was given and plays them
//! back. A saved file holds its position only: the path, the heading, the
//! pen and the progress of the playback go when the construction is read
//! again.

pub mod drawing;

use super::animation::{Animation, AnimationMode};
use super::{Construction, Def, Id, Value};
use std::collections::BTreeMap;

/// The most commands the turtles of one construction keep.
pub const MAX_TURTLE_COMMANDS: usize = 1 << 16;

/// What a turtle was told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TurtleCommand {
    /// `CmdForward`: along the heading, backwards for a negative length.
    Forward(f64),
    /// `CmdTurn`: anticlockwise, in degrees.
    Turn(f64),
    /// `CmdSetPen`: down or up.
    Pen(bool),
    /// `GeoTurtle.setCoords`: to a place without drawing.
    Coords(f64, f64),
}

/// One entry of the path, as the drawing walks it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TurtleStep {
    /// A move to a place, or to an undefined point.
    Move {
        x: f64,
        y: f64,
        time: f64,
    },
    /// A turn in radians.
    Turn {
        angle: f64,
        time: f64,
    },
    Pen(bool),
}

impl TurtleStep {
    /// The seconds the step takes at speed 1 (`TurtleCommand.getTime`).
    pub fn time(&self) -> f64 {
        match *self {
            Self::Move { time, .. } | Self::Turn { time, .. } => time,
            Self::Pen(_) => 0.0,
        }
    }
}

/// The state of a turtle beside its coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Turtle {
    steps: Vec<TurtleStep>,
    position: [f64; 2],
    coords: [f64; 2],
    heading: f64,
    sin: f64,
    cos: f64,
    pen_down: bool,
    completed: usize,
    progress: f64,
    drawn: bool,
}

impl Default for Turtle {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            position: [0.0; 2],
            coords: [0.0; 2],
            heading: 0.0,
            sin: 0.0,
            cos: 1.0,
            pen_down: true,
            completed: 0,
            progress: 0.0,
            drawn: false,
        }
    }
}

impl Turtle {
    /// The path, oldest step first.
    pub fn steps(&self) -> &[TurtleStep] {
        &self.steps
    }

    /// The steps the playback has finished.
    pub fn completed(&self) -> usize {
        self.completed
    }

    /// How much of the next step is done (`getCurrentCommandProgress`).
    pub fn progress(&self) -> f64 {
        match self.steps.get(self.completed) {
            Some(step) if self.progress != 0.0 => self.progress / step.time(),
            _ => 0.0,
        }
    }

    /// The heading in degrees (`getTurnAngle`).
    pub fn turn_angle(&self) -> f64 {
        self.heading * 180.0 / std::f64::consts::PI % 360.0
    }

    /// Whether a view drew the turtle.
    pub fn drawn(&self) -> bool {
        self.drawn
    }

    pub fn pen_down(&self) -> bool {
        self.pen_down
    }

    pub fn coords(&self) -> [f64; 2] {
        self.coords
    }

    fn value(&self) -> Value {
        let [x, y] = self.coords;
        if x.is_finite() && y.is_finite() {
            Value::Point { x, y }
        } else {
            Value::Undefined
        }
    }

    fn set_pen(&mut self, down: bool) {
        self.pen_down = down;
        self.steps.push(TurtleStep::Pen(down));
    }

    fn move_to(&mut self, [x, y]: [f64; 2], time: f64) {
        self.position = [x, y];
        self.coords = [x, y];
        // the destination is a point: undefined as a whole
        let [x, y] = if x.is_finite() && y.is_finite() {
            [x, y]
        } else {
            [f64::NAN; 2]
        };
        self.steps.push(TurtleStep::Move { x, y, time });
    }

    fn perform(&mut self, command: TurtleCommand) {
        match command {
            TurtleCommand::Forward(length) => {
                let [x, y] = self.position;
                self.move_to([x + length * self.cos, y + length * self.sin], length.abs());
            }
            TurtleCommand::Turn(degrees) => {
                let angle = degrees * std::f64::consts::PI / 180.0;
                self.heading += angle;
                self.sin = self.heading.sin();
                self.cos = self.heading.cos();
                self.steps.push(TurtleStep::Turn {
                    angle,
                    time: degrees.abs() / 90.0,
                });
            }
            TurtleCommand::Pen(down) => self.set_pen(down),
            TurtleCommand::Coords(x, y) => {
                // the command lifts the pen again when it is performed
                let down = self.pen_down;
                self.set_pen(false);
                self.move_to([x, y], 0.0);
                self.set_pen(false);
                self.set_pen(false);
                self.set_pen(down);
            }
        }
    }

    /// `doStepTurtle` at speed 1.
    fn play(&mut self, seconds: f64) -> bool {
        if self.completed >= self.steps.len() {
            return false;
        }
        self.progress += seconds;
        loop {
            let time = self.steps[self.completed].time();
            // an undefined time is never over
            if self.progress.is_nan() || time.is_nan() || self.progress < time {
                return true;
            }
            self.completed += 1;
            self.progress -= time;
            if self.completed == self.steps.len() {
                self.progress = 0.0;
                return true;
            }
        }
    }
}

impl TurtleCommand {
    /// The steps the command adds to the path, each with an update of its
    /// own (`GeoTurtle.addCommand`).
    pub fn steps(&self) -> usize {
        match self {
            Self::Coords(..) => 5,
            _ => 1,
        }
    }
}

/// `new DrawTurtle`: the drawing of a turtle puts it where it is.
const DRAWING_STEPS: usize = 5;

impl Construction {
    /// `label = Turtle()`: at the origin, animated but not started.
    pub(crate) fn add_turtle(&mut self, label: &str) -> Result<Id, String> {
        let id = Id(self.len());
        self.turtles.insert(id, Turtle::default());
        if let Err(error) = self.add(label, Def::Turtle) {
            self.turtles.remove(&id);
            return Err(error.to_string());
        }
        self.draw_turtle(id);
        self.restore_animation(
            id,
            Animation::playing(0.1, AnimationMode::Oscillating),
            false,
        );
        Ok(id)
    }

    /// The turtle `id`; `None` for any other object.
    pub fn turtle(&self, id: Id) -> Option<&Turtle> {
        self.turtles.get(&id)
    }

    /// The turtles of the construction.
    pub fn turtles(&self) -> impl Iterator<Item = Id> + '_ {
        self.turtles.map.keys().copied()
    }

    pub(super) fn turtle_value(&self, id: Id) -> Value {
        self.turtles
            .get(&id)
            .map_or(Value::Undefined, Turtle::value)
    }

    fn turtle_room(&self, steps: usize) -> bool {
        self.turtles.used + steps <= MAX_TURTLE_COMMANDS
    }

    /// Gives a turtle a command and updates what reads it; `false` when its
    /// path can hold no more.
    pub fn command_turtle(&mut self, id: Id, command: TurtleCommand) -> Result<bool, String> {
        if self.turtles.get(&id).is_none() {
            return Err(format!("`{}` is not a turtle", self.label(id)));
        }
        if !self.turtle_room(command.steps()) {
            return Ok(false);
        }
        self.turtles.perform(id, command);
        self.refresh_turtle(id);
        Ok(true)
    }

    fn refresh_turtle(&mut self, id: Id) {
        self.reset_replay_flags();
        let value = self.turtle_value(id);
        self.values[id.0] = self.store_point_coordinates(id.0, value);
        self.propagate(id);
    }

    /// The view drew the turtle for the first time: its path goes on from
    /// where it is. An undefined turtle has no drawing.
    /// Returns whether the turtle was not drawn before.
    pub fn draw_turtle(&mut self, id: Id) -> bool {
        let Some(turtle) = self.turtles.get(&id) else {
            return false;
        };
        let [x, y] = turtle.coords;
        if turtle.drawn || !x.is_finite() || !y.is_finite() || !self.turtle_room(DRAWING_STEPS) {
            return false;
        }
        if let Some(turtle) = self.turtles.get_mut(id) {
            turtle.drawn = true;
        }
        self.turtles.perform(id, TurtleCommand::Coords(x, y));
        true
    }

    /// The view stopped drawing the turtle; the path stays.
    pub fn forget_turtle_drawing(&mut self, id: Id) {
        if let Some(turtle) = self.turtles.get_mut(id) {
            turtle.drawn = false;
        }
    }

    /// What the reference has after it read a turtle no view draws: the
    /// coordinates without a path, going on from the origin.
    pub fn reset_undrawn_turtle(&mut self, id: Id) {
        if let Some(coords) = self.turtles.get(&id).map(|t| t.coords) {
            self.turtles.insert(
                id,
                Turtle {
                    coords,
                    ..Turtle::default()
                },
            );
        }
    }

    /// The coordinates a file saved; the path is not saved.
    pub fn restore_turtle(&mut self, id: Id, x: f64, y: f64) -> Result<(), String> {
        if self.turtles.get(&id).is_none() {
            return Err(format!("`{}` is not a turtle", self.label(id)));
        }
        self.turtles.insert(
            id,
            Turtle {
                coords: [x, y],
                ..Turtle::default()
            },
        );
        self.draw_turtle(id);
        self.refresh_turtle(id);
        Ok(())
    }

    /// Every turtle as a file read again has it: the paths are gone and the
    /// animations are on (`CmdTurtle` sets them again).
    pub(crate) fn reload_turtles(&mut self) {
        let turtles: Vec<(Id, [f64; 2])> = self
            .turtles
            .map
            .iter()
            .map(|(&id, t)| (id, t.coords))
            .collect();
        for (id, coords) in turtles {
            let drawn = self.turtles.get(&id).is_some_and(|t| t.drawn);
            self.turtles.insert(
                id,
                Turtle {
                    coords,
                    ..Turtle::default()
                },
            );
            if drawn {
                self.draw_turtle(id);
            }
            self.set_animation_playing(id, true);
        }
    }

    /// Takes over the turtles of `old` after a rebuild of the same journal
    /// that the reference does not make: a turtle that is where it was keeps
    /// its path. `renamed` is the old and the new label of an object that
    /// has another label now.
    pub fn carry_turtles_from(&mut self, old: &Construction, renamed: Option<(&str, &str)>) {
        for &old_id in old.turtles.map.keys() {
            let label = old.label(old_id);
            let label = match renamed {
                Some((from, to)) if from == label => to,
                _ => label,
            };
            if let Some(id) = self.id(label) {
                self.carry_turtle(id, old, old_id);
            }
        }
    }

    /// The turtle `id` goes on as the turtle `old_id` of `old`, when it is at
    /// the same place and there is room for its path.
    fn carry_turtle(&mut self, id: Id, old: &Construction, old_id: Id) {
        let (Some(turtle), Some(new)) = (old.turtles.get(&old_id), self.turtles.get(&id)) else {
            return;
        };
        let bits =
            |[x, y]: [f64; 2]| [x, y].map(|v| if v.is_nan() { None } else { Some(v.to_bits()) });
        let free = MAX_TURTLE_COMMANDS - self.turtles.used + new.steps.len();
        if bits(new.coords) != bits(turtle.coords) || turtle.steps.len() > free {
            return;
        }
        self.turtles.insert(id, turtle.clone());
        if let Some(&animation) = old.animations.get(&old_id) {
            self.animations.insert(id, animation);
        }
        self.refresh_turtle(id);
    }

    pub(super) fn turtle_step(&mut self, id: Id, frame_rate: f64) -> bool {
        self.turtles
            .get_mut(id)
            .is_some_and(|turtle| turtle.play(1.0 / frame_rate))
    }

    /// The label of a turtle that has no name of its own.
    pub fn next_turtle_label(&self) -> String {
        (1usize..)
            .map(|n| format!("turtle{n}"))
            .find(|label| self.id(label).is_none())
            .unwrap_or_default()
    }
}

/// The turtles of a construction and how many steps their paths have.
#[derive(Clone, Debug, Default)]
pub(super) struct Turtles {
    map: BTreeMap<Id, Turtle>,
    used: usize,
}

impl Turtles {
    pub(super) fn get(&self, id: &Id) -> Option<&Turtle> {
        self.map.get(id)
    }

    /// For what adds no step.
    fn get_mut(&mut self, id: Id) -> Option<&mut Turtle> {
        self.map.get_mut(&id)
    }

    fn perform(&mut self, id: Id, command: TurtleCommand) {
        if let Some(turtle) = self.map.get_mut(&id) {
            turtle.perform(command);
            self.used += command.steps();
        }
    }

    pub(super) fn insert(&mut self, id: Id, turtle: Turtle) {
        self.used += turtle.steps.len();
        if let Some(old) = self.map.insert(id, turtle) {
            self.used -= old.steps.len();
        }
    }

    pub(super) fn remove(&mut self, id: &Id) -> Option<Turtle> {
        let turtle = self.map.remove(id)?;
        self.used -= turtle.steps.len();
        Some(turtle)
    }

    /// Removes the turtles from `id` on.
    pub(super) fn truncate(&mut self, id: Id) {
        for turtle in self.map.split_off(&id).values() {
            self.used -= turtle.steps.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turtle() -> (Construction, Id) {
        let mut c = Construction::new();
        let id = c.add_turtle("T").unwrap();
        (c, id)
    }

    #[test]
    fn a_turtle_walks_and_is_a_point() {
        let (mut c, id) = turtle();
        assert_eq!(c.turtle(id).unwrap().steps().len(), DRAWING_STEPS);
        crate::script::exec(&mut c, "a = x(T)").unwrap();
        assert!(c.command_turtle(id, TurtleCommand::Forward(3.0)).unwrap());
        assert_eq!(c.value(id), Value::Point { x: 3.0, y: 0.0 });
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(3.0));
        c.command_turtle(id, TurtleCommand::Turn(90.0)).unwrap();
        c.command_turtle(id, TurtleCommand::Forward(2.0)).unwrap();
        let Value::Point { x, y } = c.value(id) else {
            panic!("a turtle is a point")
        };
        assert!((x - 3.0).abs() < 1e-12 && (y - 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_path_is_bounded() {
        let (mut c, id) = turtle();
        let other = c.add_turtle("U").unwrap();
        for _ in 0..MAX_TURTLE_COMMANDS - 2 * DRAWING_STEPS {
            assert!(c.command_turtle(id, TurtleCommand::Pen(false)).unwrap());
        }
        assert!(!c.command_turtle(id, TurtleCommand::Pen(false)).unwrap());
        assert!(!c
            .command_turtle(other, TurtleCommand::Forward(1.0))
            .unwrap());
        c.forget_turtle_drawing(other);
        assert!(!c.draw_turtle(other));
    }

    #[test]
    fn undefined_and_infinite_steps_never_end() {
        for length in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX] {
            let (mut c, id) = turtle();
            c.command_turtle(id, TurtleCommand::Forward(length))
                .unwrap();
            c.command_turtle(id, TurtleCommand::Turn(length)).unwrap();
            c.set_animation_running(true);
            for _ in 0..1000 {
                c.animate(6.0);
            }
            let t = c.turtle(id).unwrap();
            assert_eq!(t.completed(), DRAWING_STEPS);
        }
    }

    #[test]
    fn a_long_path_of_no_time_plays_in_one_frame() {
        let (mut c, id) = turtle();
        while c.command_turtle(id, TurtleCommand::Pen(false)).unwrap() {}
        c.set_animation_running(true);
        assert!(c.animate(30.0));
        assert_eq!(c.turtle(id).unwrap().completed(), MAX_TURTLE_COMMANDS);
        assert!(!c.animate(30.0));
    }

    #[test]
    fn a_rollback_takes_the_turtle_back() {
        let (mut c, _) = turtle();
        let at = c.checkpoint();
        c.add_turtle("U").unwrap();
        c.rollback(at).unwrap();
        assert_eq!(c.turtles().count(), 1);
        assert!(c.id("U").is_none());
    }
}
