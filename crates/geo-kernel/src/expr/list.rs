//! The elements of list objects (`{1, 2, 3}`, `Sequence(n)`).
//!
//! A list keeps its elements in its expression's entry, flattened: the
//! top-level elements come first, and an element that is itself a list
//! names the run of slots, further on in the same buffer, that holds its
//! elements. The object's [`Value::List`] only carries the length. The
//! slots can own text, and [`List`] reads the elements from the buffer.
//!
//! A slot that is an image ([`Image`]) names the object a transformation
//! of the list mapped (`Dilate`, `ApplyMatrix`, `Translate`, `Rotate`,
//! `Mirror`, `Shear`, `Stretch`, and the inversion in a circle) and the
//! chain of maps it applied; the image is read from the object whenever it
//! is sampled. An expression object whose root selects a curve, a function,
//! a polygon or a polyline copies that slot into its own entry
//! (`AlgoListElement`). A slot that is a part of a conic ([`Slot::part`])
//! holds the arc or the sector a transformation of its list made.

use crate::algo::arc::ArcData;
use crate::algo::conic_nd::ConicData;
use crate::algo::transform::Map;
use crate::algo::vector::matrix::Matrix;
use crate::kernel::angle::AngleGeometry;
use crate::kernel::{Construction, Id, Kind, Value};
use std::sync::Arc;

// The largest two ids belong to the axes. Ordinary ids index vectors.
const NO_OBJECT: Id = Id(usize::MAX - 2);

/// One element of a list: its kind (also when it is undefined), its value,
/// and for a nested list where its elements start.
#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub(crate) kind: Kind,
    /// A point in the coordinate style `COORD_COMPLEX`: a complex number,
    /// which prints and counts as one (`GeoVec2D` in that style).
    pub(crate) complex: bool,
    pub(crate) value: Value,
    pub(crate) start: u32,
    /// A named geometric object whose equality uses its construction data.
    object: Id,
    equation_revision: u64,
    extra: Option<Arc<SlotExtra>>,
}

#[derive(Debug)]
struct SlotConic(ConicData);

impl PartialEq for SlotConic {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&other.0)
    }
}

/// A part of a conic that a transformation of its list made: unlike a
/// named part, the slot holds its parameters itself.
#[derive(Debug)]
struct SlotPart(Box<ArcData>);

impl PartialEq for SlotPart {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&other.0)
    }
}

/// The map a transformation of a list applied to one of its leaves
/// (`AlgoTransformation.transformList`), with the values the command read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ImageTransform {
    /// `ApplyMatrix`: the matrix as `MyList.getCellAsDouble` read it.
    Matrix(Matrix),
    /// `Dilate`: the factor and the centre of the dilation.
    Dilate { ratio: f64, center: (f64, f64) },
    /// `Translate`, `Rotate`, `Mirror` in a point or a line, `Shear` and
    /// `Stretch`: a map of the plane.
    Affine(Map),
    /// `Mirror` in a circle: the inversion in the circle of `radius`
    /// around `center`.
    Invert { center: (f64, f64), radius: f64 },
}

/// The image of a named curve, function, polygon or polyline under the
/// transformations of the lists it is an element of, the innermost first.
/// Nothing is copied: the image is read from the object whenever it is
/// sampled, so it follows the object, and a chain costs one evaluation
/// per link.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Image {
    pub(crate) source: Id,
    /// The kind of the source object. A function graph is read as the
    /// curve `(t, f(t))` wherever the image is a curve.
    pub(crate) kind: Kind,
    transforms: Chain,
}

/// The transformations of an image: none, one, or more. The first two
/// need no allocation.
#[derive(Clone, Debug, PartialEq)]
enum Chain {
    Empty,
    One(ImageTransform),
    Many(Box<[ImageTransform]>),
}

/// The most transformations one image chains. Sampling walks the chain
/// recursively, so its length bounds the depth of that recursion.
pub(crate) const MAX_IMAGE_TRANSFORMS: usize = 64;

impl Chain {
    fn len(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::One(_) => 1,
            Self::Many(transforms) => transforms.len(),
        }
    }

    fn push(self, transform: ImageTransform) -> Self {
        match self {
            Self::Empty => Self::One(transform),
            Self::One(first) => Self::Many(Box::new([first, transform])),
            Self::Many(transforms) => {
                let mut transforms = transforms.to_vec();
                transforms.push(transform);
                Self::Many(transforms.into_boxed_slice())
            }
        }
    }

    fn iter(&self) -> Transforms<'_> {
        match self {
            Self::Empty => Transforms {
                head: None,
                rest: &[],
            },
            Self::One(transform) => Transforms {
                head: Some(transform),
                rest: &[],
            },
            Self::Many(transforms) => Transforms {
                head: None,
                rest: transforms.as_ref(),
            },
        }
    }
}

/// The transformations of an image, the innermost first.
pub(crate) struct Transforms<'a> {
    head: Option<&'a ImageTransform>,
    rest: &'a [ImageTransform],
}

impl<'a> Iterator for Transforms<'a> {
    type Item = &'a ImageTransform;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(head) = self.head.take() {
            return Some(head);
        }
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(first)
    }
}

impl DoubleEndedIterator for Transforms<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if let Some((last, rest)) = self.rest.split_last() {
            self.rest = rest;
            return Some(last);
        }
        self.head.take()
    }
}

impl Image {
    /// The image of `source` under nothing: what a leaf names.
    pub(crate) fn of(source: Id, kind: Kind) -> Self {
        Self {
            source,
            kind,
            transforms: Chain::Empty,
        }
    }

    /// The image with `transform` applied to it (`outGeo.set` followed by
    /// the transformation of the output); `None` past
    /// [`MAX_IMAGE_TRANSFORMS`] links, which leaves the image undefined.
    pub(crate) fn then(mut self, transform: ImageTransform) -> Option<Self> {
        (self.transforms.len() < MAX_IMAGE_TRANSFORMS).then(|| {
            self.transforms = self.transforms.push(transform);
            self
        })
    }

    /// The transformations, the innermost first.
    pub(crate) fn transforms(&self) -> Transforms<'_> {
        self.transforms.iter()
    }
}

/// A function `Sequence` or `Zip` copied from one a command made: the
/// tree, with the variables of the walk read as their values.
#[derive(Clone)]
pub(crate) struct SlotFunction(Arc<super::Entry>);

impl std::fmt::Debug for SlotFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SlotFunction")
    }
}

impl PartialEq for SlotFunction {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Debug, PartialEq)]
enum SlotExtra {
    Angle(AngleGeometry),
    Function(SlotFunction),
    Conic(Box<SlotConic>),
    Implicit(Vec<Vec<f64>>),
    Image(Image),
    Text(String),
    /// An arc or a sector that a transformation of its list made.
    Part(Box<SlotPart>),
    /// The kept shape of an undefined list: the kind of every element, a
    /// nested list by the kinds of its own elements.
    ListShape(Arc<[ListShape]>),
    InfiniteCircle,
    /// A polygon or polyline that `Sequence` or `Zip` copied: its vertices,
    /// `None` for one that is undefined.
    Vertices(Arc<[Option<(f64, f64)>]>),
    Polynomial(crate::cas::Poly),
    Symbolic(String),
    /// A function the Giac backend read from its output (the `giac` feature).
    #[cfg(feature = "giac")]
    Giac(super::cas::GiacFunction),
    #[cfg(feature = "giac")]
    GiacCurve(Box<[super::cas::GiacFunction; 2]>),
    #[cfg(feature = "giac")]
    GiacImplicit(Vec<Vec<f64>>, String),
    #[cfg(feature = "giac")]
    GiacConic(Box<SlotConic>, String),
}

/// One element of the kept shape of an undefined list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ListShape {
    Leaf(Kind),
    List(Arc<[ListShape]>),
}

/// The shape of a run of slots: the kind of each element, a nested list by
/// the shape of its run, read with `read`. `None` past `budget` elements,
/// nested ones included.
pub(crate) fn shape_of(
    mut read: impl FnMut(u32) -> Option<Slot>,
    start: u32,
    len: u32,
    mut budget: usize,
) -> Option<Arc<[ListShape]>> {
    fn build(
        read: &mut impl FnMut(u32) -> Option<Slot>,
        start: u32,
        len: u32,
        left: &mut usize,
    ) -> Option<Arc<[ListShape]>> {
        let mut shape = Vec::with_capacity(len as usize);
        for i in start..start + len {
            *left = left.checked_sub(1)?;
            let slot = read(i)?;
            shape.push(match slot.run() {
                Some((s, n)) => ListShape::List(build(read, s, n, left)?),
                None => ListShape::Leaf(slot.kind),
            });
        }
        Some(shape.into())
    }
    build(&mut read, start, len, &mut budget)
}

impl ListShape {
    /// The number of elements of the shape, nested lists included.
    pub(crate) fn len(shape: &[Self]) -> usize {
        shape
            .iter()
            .map(|s| match s {
                Self::Leaf(_) => 1,
                Self::List(inner) => 1 + Self::len(inner),
            })
            .sum()
    }
}

impl Slot {
    /// The numeric field, including NaN and infinity.
    pub(super) fn numeric_cell(&self) -> Option<f64> {
        match (self.kind, self.value, self.start) {
            (_, Value::Number(v), _) => Some(v),
            (Kind::Number, Value::Undefined, 1) => Some(f64::INFINITY),
            (Kind::Number, Value::Undefined, 2) => Some(f64::NEG_INFINITY),
            (Kind::Number | Kind::Angle, Value::Undefined, _) => Some(f64::NAN),
            _ => None,
        }
    }

    pub(crate) fn undefined(kind: Kind) -> Slot {
        Slot {
            kind,
            complex: false,
            value: Value::Undefined,
            start: 0,
            object: NO_OBJECT,
            equation_revision: 0,
            extra: None,
        }
    }

    pub(super) fn undefined_list(shape: Arc<[ListShape]>) -> Slot {
        Slot {
            extra: Some(Arc::new(SlotExtra::ListShape(shape))),
            ..Self::undefined(Kind::List)
        }
    }

    pub(super) fn list_shape(&self) -> Option<&[ListShape]> {
        match self.extra.as_deref()? {
            SlotExtra::ListShape(shape) => Some(shape),
            _ => None,
        }
    }

    pub(crate) fn with_value(kind: Kind, value: Value) -> Slot {
        Self {
            value,
            ..Self::undefined(kind)
        }
    }

    pub(super) fn with_angle(value: Value, geometry: Option<AngleGeometry>) -> Self {
        let mut slot = Self::with_value(Kind::Angle, value);
        slot.extra = geometry.map(|g| Arc::new(SlotExtra::Angle(g)));
        slot
    }

    /// A number element. An infinite one keeps its value, like a number
    /// object (`GeoNumeric.isDefined` only refuses NaN).
    pub(crate) fn number(v: f64) -> Slot {
        if v.is_nan() {
            Slot::undefined(Kind::Number)
        } else {
            Slot::with_value(Kind::Number, Value::Number(v))
        }
    }

    /// A point or vector element (`kind`).
    pub(crate) fn coords(kind: Kind, x: f64, y: f64) -> Slot {
        if x.is_nan() || y.is_nan() {
            return Slot::undefined(kind);
        }
        let value = if kind == Kind::Vector {
            Value::Vector { x, y }
        } else {
            Value::Point { x, y }
        };
        Slot {
            kind,
            complex: false,
            value,
            start: 0,
            object: NO_OBJECT,
            equation_revision: 0,
            extra: None,
        }
    }

    /// A complex number element: a point in the style `COORD_COMPLEX`.
    pub(crate) fn complex(x: f64, y: f64) -> Slot {
        if x.is_nan() || y.is_nan() {
            let mut slot = Slot::undefined(Kind::Point);
            slot.complex = true;
            return slot;
        }
        Slot {
            complex: true,
            ..Slot::coords(Kind::Point, x, y)
        }
    }

    pub(crate) fn line(value: Value) -> Slot {
        debug_assert!(matches!(value, Value::Line { .. }));
        Slot {
            value,
            ..Slot::undefined(Kind::Line)
        }
    }

    pub(crate) fn point(value: Value) -> Slot {
        debug_assert!(matches!(
            value,
            Value::Point { .. }
                | Value::HomogeneousPoint { .. }
                | Value::NormalizedPointAtInfinity { .. }
                | Value::Undefined
        ));
        Slot {
            kind: Kind::Point,
            complex: false,
            value,
            start: 0,
            object: NO_OBJECT,
            equation_revision: 0,
            extra: None,
        }
    }

    pub(super) fn with_conic(data: ConicData, kind: Kind, value: Value) -> Self {
        Self {
            extra: Some(Arc::new(SlotExtra::Conic(Box::new(SlotConic(data))))),
            ..Self::with_value(kind, value)
        }
    }

    /// An image of a named curve, function, polygon or polyline under the
    /// transformations of its lists. `value` is what the image shows: the
    /// parameter range of a curve, the area of a polygon.
    pub(super) fn of_image(image: Image, kind: Kind, value: Value) -> Self {
        Self {
            value,
            extra: Some(Arc::new(SlotExtra::Image(image))),
            ..Self::undefined(kind)
        }
    }

    /// The image this slot holds, when it is one.
    pub(crate) fn image(&self) -> Option<&Image> {
        match self.extra.as_deref()? {
            SlotExtra::Image(image) => Some(image),
            _ => None,
        }
    }

    /// An arc or a sector a transformation of its list made, with the
    /// value it shows: its length or its area.
    pub(super) fn with_part(data: ArcData, kind: Kind, value: Value) -> Self {
        Self {
            value,
            extra: Some(Arc::new(SlotExtra::Part(Box::new(SlotPart(Box::new(
                data,
            )))))),
            ..Self::undefined(kind)
        }
    }

    /// A polygon or polyline copied with its vertices, showing `value`.
    pub(super) fn with_vertices(
        kind: Kind,
        value: Value,
        vertices: Arc<[Option<(f64, f64)>]>,
    ) -> Self {
        Self {
            value,
            extra: Some(Arc::new(SlotExtra::Vertices(vertices))),
            ..Self::undefined(kind)
        }
    }

    /// The vertices of a copied polygon or polyline.
    pub(crate) fn vertices(&self) -> Option<&[Option<(f64, f64)>]> {
        match self.extra.as_deref()? {
            SlotExtra::Vertices(vertices) => Some(vertices),
            _ => None,
        }
    }

    /// The work of copying this slot: one unit, and one per vertex it holds.
    pub(crate) fn copy_cost(&self) -> u64 {
        1 + self.vertices().map_or(0, |v| v.len() as u64)
            + self.function_tree().map_or(0, |e| e.nodes.len() as u64)
    }

    /// The part of a conic this slot holds, when it is one.
    pub(crate) fn part(&self) -> Option<&ArcData> {
        match self.extra.as_deref()? {
            SlotExtra::Part(part) => Some(&part.0),
            _ => None,
        }
    }

    /// Whether the slot shows a named object, or an image whose source is
    /// one: either can change data held outside its value.
    fn tracks_object(&self) -> bool {
        self.object != NO_OBJECT || matches!(self.extra.as_deref(), Some(SlotExtra::Image(_)))
    }

    pub(super) fn conic(&self, c: &Construction) -> Option<ConicData> {
        match self.extra.as_deref() {
            Some(SlotExtra::Conic(record)) => Some(record.0),
            #[cfg(feature = "giac")]
            Some(SlotExtra::GiacConic(record, _)) => Some(record.0),
            _ => c.conic(self.object_id()?),
        }
    }

    pub(crate) fn text(value: impl Into<String>, object: Option<Id>) -> Slot {
        Slot {
            kind: Kind::Text,
            complex: false,
            value: Value::Text,
            start: 0,
            object: object.unwrap_or(NO_OBJECT),
            equation_revision: 0,
            extra: Some(Arc::new(SlotExtra::Text(value.into()))),
        }
    }

    pub(crate) fn text_value(&self) -> Option<&str> {
        match self.extra.as_deref()? {
            SlotExtra::Text(value) => Some(value),
            _ => None,
        }
    }

    /// A copy of a function tree (see [`SlotFunction`]).
    pub(crate) fn function_copy(entry: super::Entry) -> Slot {
        let (kind, value) = match entry.nodes[entry.root as usize] {
            super::Node::SystemFunction(..) => (Kind::FunctionNVar, Value::FunctionNVar),
            _ => (Kind::Function, Value::Function),
        };
        Slot {
            value,
            extra: Some(Arc::new(SlotExtra::Function(SlotFunction(Arc::new(entry))))),
            ..Self::undefined(kind)
        }
    }

    /// The tree a copied function holds.
    pub(crate) fn function_tree(&self) -> Option<&super::Entry> {
        match self.extra.as_deref()? {
            SlotExtra::Function(f) => Some(&f.0),
            _ => None,
        }
    }

    pub(super) fn polynomial(value: crate::cas::Poly) -> Slot {
        Slot {
            value: Value::Function,
            extra: Some(Arc::new(SlotExtra::Polynomial(value))),
            ..Self::undefined(Kind::Function)
        }
    }

    #[cfg(feature = "giac")]
    pub(super) fn giac_function(value: super::cas::GiacFunction) -> Slot {
        Slot {
            value: Value::Function,
            extra: Some(Arc::new(SlotExtra::Giac(value))),
            ..Self::undefined(Kind::Function)
        }
    }

    #[cfg(feature = "giac")]
    pub(super) fn giac_curve(coordinates: [super::cas::GiacFunction; 2]) -> Slot {
        Slot {
            value: Value::Curve {
                start: -10.0,
                end: 10.0,
            },
            extra: Some(Arc::new(SlotExtra::GiacCurve(Box::new(coordinates)))),
            ..Self::undefined(Kind::Curve)
        }
    }

    #[cfg(feature = "giac")]
    pub(super) fn giac_conic(data: ConicData, value: Value, equation: String) -> Slot {
        Slot {
            extra: Some(Arc::new(SlotExtra::GiacConic(
                Box::new(SlotConic(data)),
                equation,
            ))),
            ..Self::with_value(Kind::Conic, value)
        }
    }

    #[cfg(feature = "giac")]
    pub(super) fn giac_implicit(coefficients: Vec<Vec<f64>>, equation: String) -> Slot {
        Slot {
            value: Value::ImplicitCurve,
            extra: Some(Arc::new(SlotExtra::GiacImplicit(coefficients, equation))),
            ..Self::undefined(Kind::ImplicitCurve)
        }
    }

    pub(crate) fn with_implicit(coefficients: Vec<Vec<f64>>) -> Self {
        Self {
            extra: Some(Arc::new(SlotExtra::Implicit(coefficients))),
            ..Self::with_value(Kind::ImplicitCurve, Value::ImplicitCurve)
        }
    }

    pub(super) fn with_symbolic(mut self, text: String) -> Self {
        self.extra = Some(Arc::new(SlotExtra::Symbolic(text)));
        self
    }

    /// Whether this is an angle with the geometry it is drawn by.
    pub(super) fn draws_angle(&self) -> bool {
        matches!(self.extra.as_deref(), Some(SlotExtra::Angle(_)))
    }

    pub(crate) fn object_id(&self) -> Option<Id> {
        (self.object != NO_OBJECT).then_some(self.object)
    }

    pub(crate) fn with_object(mut self, object: Id) -> Slot {
        self.object = object;
        self
    }

    /// Marks a point element as a complex number, or clears the mark.
    pub(crate) fn with_complex(mut self, complex: bool) -> Slot {
        self.complex = complex && self.kind == Kind::Point;
        self
    }

    pub(super) fn detach_graph_object(mut self) -> Self {
        if matches!(self.kind, Kind::Point | Kind::Segment) {
            self.object = NO_OBJECT;
        }
        self
    }

    pub(crate) fn shown(&self) -> Value {
        self.value.cartesian()
    }

    pub(crate) fn boolean(b: bool) -> Slot {
        Slot {
            kind: Kind::Boolean,
            complex: false,
            value: Value::Bool(b),
            start: 0,
            object: NO_OBJECT,
            equation_revision: 0,
            extra: None,
        }
    }

    /// A nested list of `len` elements from `start` on.
    pub(crate) fn list(start: u32, len: u32) -> Slot {
        Slot {
            kind: Kind::List,
            complex: false,
            value: Value::List { len },
            start,
            object: NO_OBJECT,
            equation_revision: 0,
            extra: None,
        }
    }

    pub(super) fn object(c: &Construction, id: Id) -> Self {
        let kind = c.kind(id);
        let equation_revision = match kind {
            Kind::Line | Kind::Ray | Kind::Circle | Kind::Conic => c
                .equation_display_revision(id)
                .map_or(0, |rev| rev.wrapping_add(1)),
            _ => 0,
        };
        Self {
            kind,
            complex: kind == Kind::Point
                && c.coordinate_mode(id) == Some(crate::algo::point::CoordMode::Complex),
            value: c.value(id),
            start: 0,
            object: id,
            equation_revision,
            extra: (kind == Kind::Circle && c.has_infinite_circle_center(id))
                .then(|| Arc::new(SlotExtra::InfiniteCircle)),
        }
    }

    /// The current state of object `id` as an element that reads no object
    /// (a copy, as `AlgoSequence` makes of its expression); `None` for a
    /// kind it cannot hold.
    pub(crate) fn detached(c: &Construction, id: Id) -> Option<Self> {
        let kind = c.kind(id);
        let value = c.value(id);
        if !value.is_defined() {
            return Some(Self::undefined(kind));
        }
        Some(match kind {
            Kind::Number | Kind::Boolean | Kind::Vector | Kind::Segment | Kind::Ray => {
                Self::with_value(kind, value)
            }
            Kind::Angle => Self::with_angle(value, c.list_angle_geometry(id)),
            Kind::Point => Self::point(value),
            Kind::Line => Self::line(value),
            Kind::Circle | Kind::Conic => Self::with_conic(c.conic(id)?, kind, value),
            Kind::Polygon | Kind::PolyLine => {
                Self::with_vertices(kind, value, c.vertices(id).collect())
            }
            // `GeoConicPart.set` leaves the arc length of the copy at zero.
            Kind::Arc | Kind::Sector => Self::with_part(c.arc(id)?.conditional_copy(), kind, value),
            _ => return None,
        })
    }

    pub(super) fn copy_for_tool(&self, source: &Construction) -> Self {
        let Some(id) = self.object_id() else {
            if self.image().is_some() {
                return Self::undefined(self.kind);
            }
            return self.clone();
        };
        let copied = match self.kind {
            Kind::Text => self.text_value().map(|text| Self::text(text, None)),
            Kind::Function => super::portable_tool_function(source, id).map(Self::function_copy),
            _ => Self::detached(source, id),
        };
        copied
            .unwrap_or_else(|| Self::with_value(self.kind, self.value))
            .with_complex(self.complex)
    }

    pub(super) fn is_defined(&self) -> bool {
        self.value.is_defined() || matches!(self.extra.as_deref(), Some(SlotExtra::InfiniteCircle))
    }

    /// The run of a nested list, if this is one.
    pub(crate) fn run(&self) -> Option<(u32, u32)> {
        match self.value {
            Value::List { len } => Some((self.start, len)),
            _ => None,
        }
    }

    /// Bit equality, so that a change from `0` to `-0` is seen.
    fn same(&self, other: &Slot) -> bool {
        if self.extra != other.extra
            || self.object != other.object
            || self.equation_revision != other.equation_revision
            || self.complex != other.complex
        {
            return false;
        }
        if self.tracks_object()
            && (self.value != other.value
                || self.kind == Kind::Line && !self.value.is_defined()
                || self.image().is_some()
                || matches!(
                    self.kind,
                    Kind::Conic
                        | Kind::Curve
                        | Kind::Function
                        | Kind::FunctionNVar
                        | Kind::Polygon
                        | Kind::PolyLine
                ))
        {
            // An undefined line retains coefficients used by equality. Functions,
            // curves, and conics can change data held outside their value, and
            // so can the vertices of a polygon; so does an image, whose data is
            // read from its source.
            return false;
        }
        if matches!(self.value, Value::Circle { .. } | Value::Ray { .. })
            || matches!(other.value, Value::Circle { .. } | Value::Ray { .. })
        {
            return self.value.identical(&other.value);
        }
        if matches!(self.value, Value::Segment { .. })
            || matches!(other.value, Value::Segment { .. })
        {
            return self.value == other.value;
        }
        let bits = |v: &Value| -> [u64; 3] {
            match *v {
                Value::Number(x) => [x.to_bits(), 0, 0],
                Value::Line { a, b, c } => [a.to_bits(), b.to_bits(), c.to_bits()],
                Value::Point { x, y } | Value::Vector { x, y } => [x.to_bits(), y.to_bits(), 0],
                Value::HomogeneousPoint { x, y, z } => [x.to_bits(), y.to_bits(), z.to_bits()],
                Value::NormalizedPointAtInfinity { x, y } => {
                    [x.to_bits(), y.to_bits(), 1.0_f64.to_bits()]
                }
                Value::Bool(b) => [u64::from(b), 0, 0],
                Value::List { len } => [u64::from(len), 0, 0],
                _ => [u64::MAX; 3],
            }
        };
        if let (
            Value::Segment { x1, y1, x2, y2 },
            Value::Segment {
                x1: a,
                y1: b,
                x2: c,
                y2: d,
            },
        ) = (self.value, other.value)
        {
            return [x1, y1, x2, y2].map(f64::to_bits) == [a, b, c, d].map(f64::to_bits);
        }
        self.kind == other.kind
            && self.start == other.start
            && std::mem::discriminant(&self.value) == std::mem::discriminant(&other.value)
            && bits(&self.value) == bits(&other.value)
    }
}

/// Named geometric objects supported as entries in a literal list.
pub(super) fn object_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Arc
            | Kind::Circle
            | Kind::Conic
            | Kind::Curve
            | Kind::ImplicitCurve
            | Kind::Line
            | Kind::Locus
            | Kind::PieChart
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::Ray
            | Kind::Sector
            | Kind::Segment
    )
}

/// The kinds a list element of which an object copies (`AlgoListElement`
/// makes its element a copy of the selected one): a curve, a function, a
/// polygon, a polyline, an arc, a sector, a circle or another conic, a
/// segment, a line or a ray.
pub(crate) fn is_element_object(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Curve
            | Kind::Function
            | Kind::FunctionNVar
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::Arc
            | Kind::Sector
            | Kind::Circle
            | Kind::Conic
            | Kind::Segment
            | Kind::Line
            | Kind::Ray
    )
}

/// Parents whose changes can alter an undefined named line's equality.
pub(super) fn object_parents(c: &Construction, id: Id) -> Vec<Id> {
    let mut parents = Vec::new();
    if c.kind(id) == Kind::Line {
        crate::algo::vector::line_hidden(c, id, &mut parents);
    }
    parents
}

/// Apply the list interval to anonymous angles, including those in anonymous
/// sublists. A named object owns its own interval and its entire subtree.
pub(super) fn apply_angle_style(slots: &mut [Slot], len: u32, style: super::AngleStyle) {
    let mut pending = Vec::new();
    let mut next = Some((0, len));
    while let Some((start, len)) = next {
        for slot in &mut slots[start as usize..(start + len) as usize] {
            if slot.object_id().is_some() {
                continue;
            }
            if let Some(run) = slot.run() {
                pending.push(run);
            } else if let (Kind::Angle, Value::Number(raw)) = (slot.kind, slot.value) {
                slot.value = Value::Number(style.value(raw));
            }
        }
        next = pending.pop();
    }
}

/// Whether two flattened lists are the same, bit for bit.
pub(crate) fn same_slots(a: &[Slot], b: &[Slot]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y))
}

/// Copies the list and its nested runs breadth first, returning the new
/// address of the tracked slot if the tree contains it.
pub(crate) fn copy_tree(
    from: &[Slot],
    start: u32,
    len: u32,
    to: &mut Vec<Slot>,
    track: Option<u32>,
) -> Option<u32> {
    let mut tracked = None;
    let mut copy_run = |start, len, to: &mut Vec<Slot>| {
        let end = start + len;
        if let Some(track) = track.filter(|&k| (start..end).contains(&k)) {
            tracked = Some(to.len() as u32 + (track - start));
        }
        to.extend_from_slice(&from[start as usize..end as usize]);
    };
    let mut i = to.len();
    copy_run(start, len, to);
    while i < to.len() {
        if let Some((s, n)) = to[i].run() {
            to[i].start = to.len() as u32;
            copy_run(s, n, to);
        }
        i += 1;
    }
    tracked
}

/// Text retained by a chart label. Repeated entries share the list's
/// string instead of copying a potentially long label on each update.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextItem(Arc<SlotExtra>);

impl TextItem {
    pub(crate) fn as_str(&self) -> &str {
        match self.0.as_ref() {
            SlotExtra::Text(s) => s,
            _ => unreachable!("a text item holds a text slot"),
        }
    }
}

/// The elements of a list object, read with
/// [`Construction::elements`](crate::Construction::elements).
#[derive(Clone, Copy, Debug)]
pub struct List<'a> {
    slots: &'a [Slot],
    start: u32,
    len: u32,
    canvas_drawable: Option<bool>,
}

/// The number of entries a list can contribute to a canvas traversal.
pub const MAX_CANVAS_LIST_ITEMS: usize = 4_096;

/// The number of entries all lists together may contribute to one graphics pass.
pub const MAX_FRAME_CANVAS_LIST_ITEMS: usize = 8_192;

/// The same for an SVG file and for one query of the pointer, which are not
/// made in every frame: 16 full lists.
pub const MAX_PASS_CANVAS_LIST_ITEMS: usize = 16 * MAX_CANVAS_LIST_ITEMS;

/// The elements whose kinds are read to find out whether a list is drawn.
const MAX_PROBED_LIST_ITEMS: usize = 16 * MAX_CANVAS_LIST_ITEMS;

/// A member of the graphics traversal. A named member keeps its own
/// drawable, while an anonymous member is painted by the list.
pub struct CanvasMember<'a> {
    pub object: Option<Id>,
    pub value: Value,
    slot: &'a Slot,
}

impl CanvasMember<'_> {
    /// Text of a drawable list item, borrowed from the current evaluation.
    pub fn text(&self) -> Option<&str> {
        self.slot.text_value()
    }

    pub fn angle(&self, c: &Construction) -> Option<AngleGeometry> {
        if self.slot.kind != Kind::Angle {
            return None;
        }
        match self.slot.extra.as_deref() {
            Some(SlotExtra::Angle(geometry)) => Some(*geometry),
            _ => c.angle_geometry(self.object?),
        }
    }

    pub fn conic(&self, c: &Construction) -> Option<ConicData> {
        self.slot.conic(c)
    }

    /// The vertices of a copied polygon or polyline.
    pub fn vertices(&self) -> Option<&[Option<(f64, f64)>]> {
        self.slot.vertices()
    }

    /// The arc or sector of an anonymous member.
    pub fn part(&self) -> Option<ArcData> {
        self.slot.part().copied()
    }

    /// Visits the outline samples of an anonymous transformed curve. The
    /// result says whether the whole parameter interval was visited.
    pub fn curve_samples(
        &self,
        c: &Construction,
        visit: impl FnMut((f64, f64)) -> std::ops::ControlFlow<()>,
    ) -> bool {
        let (Some(image), Value::Curve { start, end }) = (self.slot.image(), self.value) else {
            return false;
        };
        crate::algo::curve::plot_image_samples(c, image, start, end, visit)
    }

    /// The value of an anonymous function drawn as part of this list.
    pub fn function_sample(&self, c: &Construction, x: f64) -> Option<f64> {
        List::new(std::slice::from_ref(self.slot), 1).function_sample_at(c, 0, x)
    }

    /// The graph or parametric curve of a member copied into the list, in
    /// frame pixels.
    pub fn curve_paths(
        &self,
        c: &Construction,
        frame: &crate::plot::Frame,
    ) -> Vec<crate::plot::Path> {
        if !frame.resolves() {
            return Vec::new();
        }
        if matches!(self.value, Value::Curve { .. }) && self.slot.image().is_some() {
            let mut cutter = crate::plot::Cutter::new(frame);
            self.curve_samples(c, |point| {
                cutter.line_to(point);
                std::ops::ControlFlow::Continue(())
            });
            return cutter.finish();
        }
        let list = List::new(std::slice::from_ref(self.slot), 1);
        let deadline = super::work_done().saturating_add(crate::plot::DRAW_DEADLINE);
        super::with_work_deadline(deadline, || match self.value {
            Value::Function => {
                if let Some(id) = self.slot.object_id() {
                    return crate::plot::function::object(c, id, frame, 0.0).paths;
                }
                crate::plot::function::plot(
                    &mut |x| self.function_sample(c, x).unwrap_or(f64::NAN),
                    frame,
                )
                .paths
            }
            Value::Curve { start, end } => crate::algo::curve::plot_parametric(
                frame,
                (start, end),
                |t| list.curve_sample_at(c, 0, t),
                || true,
            ),
            _ => Vec::new(),
        })
    }

    /// Endpoints that cover the view for a line or ray, or the actual
    /// endpoints of a segment or vector.
    pub fn straight_endpoints(&self, view: crate::svg::View) -> Option<[(f64, f64); 2]> {
        let (mx, my) = (0.5 * (view.xmin + view.xmax), 0.5 * (view.ymin + view.ymax));
        let reach = (view.xmax - view.xmin).hypot(view.ymax - view.ymin);
        let ends = match self.value {
            Value::Line { .. } => {
                let (a, b, k) = self.value.unit_line()?;
                let d = a * mx + b * my + k;
                let (fx, fy) = (mx - a * d, my - b * d);
                [
                    (fx - reach * b, fy + reach * a),
                    (fx + reach * b, fy - reach * a),
                ]
            }
            Value::Ray { x, y, a, b, .. } => {
                let far = (reach + (x - mx).hypot(y - my)) / a.hypot(b);
                [(x, y), (x + far * b, y - far * a)]
            }
            Value::Segment { x1, y1, x2, y2 } => [(x1, y1), (x2, y2)],
            Value::Vector { x, y } => [(0.0, 0.0), (x, y)],
            _ => return None,
        };
        ends.iter()
            .all(|&(x, y)| x.is_finite() && y.is_finite())
            .then_some(ends)
    }

    /// Finite extents of anonymous members that contribute to camera fit.
    pub fn bounds(&self, c: &Construction) -> Option<[(f64, f64); 2]> {
        if self.object.is_some() {
            return None;
        }
        match self.value {
            Value::Point { x, y } => Some([(x, y); 2]),
            Value::Segment { x1, y1, x2, y2 } => Some([(x1, y1), (x2, y2)]),
            Value::Vector { x, y } => Some([(0.0, 0.0), (x, y)]),
            Value::Ray { x, y, .. } => Some([(x, y); 2]),
            Value::Circle { cx, cy, r } => Some([(cx - r, cy - r), (cx + r, cy + r)]),
            Value::Conic {
                ty: crate::ConicType::SinglePoint,
            } => {
                let [x, y] = self.conic(c)?.midpoint;
                Some([(x, y); 2])
            }
            Value::Conic {
                ty: crate::ConicType::Circle | crate::ConicType::Ellipse,
            } => {
                let conic = self.conic(c)?;
                let [x, y] = conic.midpoint;
                let [a, b] = conic.half_axes;
                let [[ux, uy], [vx, vy]] = conic.eigenvec;
                let (dx, dy) = ((a * ux).hypot(b * vx), (a * uy).hypot(b * vy));
                Some([(x - dx, y - dy), (x + dx, y + dy)])
            }
            _ => None,
        }
    }
}

/// What an anonymous member takes of the allowance when its outline is
/// plotted in each frame: a conic or a function, some 20 us of it. The
/// pointer can pay for as many of them as one frame then paints.
const CANVAS_PLOT_COST: usize = 64;

/// A Cartesian curve takes several times as long as a function.
const CANVAS_CURVE_COST: usize = 2 * CANVAS_PLOT_COST;

/// An arc, or as much of the edges of an anonymous polygon.
const CANVAS_OUTLINE_COST: usize = 4;

/// The most one polygon takes: a list draws at least 256.
const MAX_OUTLINE_COST: usize = 16;

pub(super) fn canvas_drawable_slots(slots: &[Slot]) -> bool {
    slots.iter().all(|slot| canvas_drawable_kind(slot.kind))
}

fn canvas_drawable_kind(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Number | Kind::Boolean | Kind::InputBox | Kind::Button
    )
}

/// One element of a [`List`].
#[derive(Clone, Copy, Debug)]
pub enum Element<'a> {
    /// A non-list element and its kind; an undefined element is
    /// [`Value::Undefined`].
    Value(Kind, Value),
    /// The exact contents of a defined text.
    Text(&'a str),
    /// A defined list.
    List(List<'a>),
}

/// The shape of a coordinate list. Compute this once per list value so
/// each output of `Point(list)` can read its row in constant time.
#[derive(Clone, Copy)]
pub(super) enum CoordinateLayout {
    Flat,
    Nested,
}

impl CoordinateLayout {
    pub(super) fn of(list: List<'_>) -> Option<Self> {
        let numeric = |row: List<'_>| {
            row.iter()
                .all(|item| matches!(item, Element::Value(Kind::Number | Kind::Angle, _)))
        };
        match list.get(0)? {
            Element::List(_)
                if list
                    .iter()
                    .all(|item| matches!(item, Element::List(row) if numeric(row))) =>
            {
                Some(Self::Nested)
            }
            Element::Value(Kind::Number | Kind::Angle, _) if numeric(list) => Some(Self::Flat),
            _ => None,
        }
    }
}

pub(crate) struct CoordinateRows<'a> {
    list: List<'a>,
    layout: CoordinateLayout,
}

impl<'a> CoordinateRows<'a> {
    pub(super) fn new(list: List<'a>, layout: CoordinateLayout) -> Self {
        Self { list, layout }
    }

    pub(crate) fn len(&self) -> usize {
        match self.layout {
            CoordinateLayout::Flat => 1,
            CoordinateLayout::Nested => self.list.len(),
        }
    }

    pub(crate) fn row(&self, slot: usize) -> Option<List<'a>> {
        match self.layout {
            CoordinateLayout::Flat => (slot == 0).then_some(self.list),
            CoordinateLayout::Nested => match self.list.get(slot)? {
                Element::List(row) => Some(row),
                _ => None,
            },
        }
    }
}

impl<'a> List<'a> {
    pub(crate) fn new(slots: &'a [Slot], len: u32) -> List<'a> {
        Self::from_run(slots, 0, len)
    }

    pub(super) fn with_canvas_drawable(mut self, drawable: bool) -> Self {
        self.canvas_drawable = Some(drawable);
        self
    }

    pub(super) fn from_run(slots: &'a [Slot], start: u32, len: u32) -> List<'a> {
        List {
            slots,
            start,
            len,
            canvas_drawable: None,
        }
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether this list is a rectangular matrix of scalar objects.
    pub fn is_matrix(&self) -> bool {
        use crate::algo::vector::matrix;
        matrix::dimensions(*self, matrix::budget()).is_some()
    }

    pub(crate) fn text_item(self, k: usize) -> Option<TextItem> {
        let Element::Text(_) = self.get(k)? else {
            return None;
        };
        Some(TextItem(self.slots[self.start as usize + k].extra.clone()?))
    }

    /// The element at `k`, from 0.
    pub fn get(&self, k: usize) -> Option<Element<'a>> {
        if k >= self.len() {
            return None;
        }
        let slot = &self.slots[self.start as usize + k];
        Some(match slot.run() {
            Some((start, len)) => Element::List(List::from_run(self.slots, start, len)),
            None => slot
                .text_value()
                .map_or_else(|| Element::Value(slot.kind, slot.shown()), Element::Text),
        })
    }

    /// Visits members eligible for graphics, with one allowance shared by
    /// the entire list tree. Named elements have their own drawables.
    /// Returns whether traversal finished within the allowance.
    pub fn canvas_members(
        self,
        c: &Construction,
        frame_remaining: &mut usize,
        mut visit: impl FnMut(CanvasMember<'a>) -> std::ops::ControlFlow<()>,
    ) -> bool {
        let limit = (*frame_remaining).min(MAX_CANVAS_LIST_ITEMS);
        let mut remaining = limit;
        let drawable = self.canvas_drawable.unwrap_or_else(|| {
            let mut probe = if limit == 0 { 0 } else { MAX_PROBED_LIST_ITEMS };
            let drawable = self.probe_canvas_drawable(&mut probe);
            if !drawable {
                // the visits of a list that is drawn pay for its probe
                remaining -= (MAX_PROBED_LIST_ITEMS - probe).div_ceil(16).min(limit);
            }
            drawable
        });
        let complete = if drawable {
            self.visit_canvas_members(c, &mut remaining, &mut visit, true)
                .is_continue()
        } else {
            false
        };
        *frame_remaining -= limit - remaining;
        complete
    }

    fn probe_canvas_drawable(self, remaining: &mut usize) -> bool {
        for index in 0..self.len() {
            if *remaining == 0 {
                return false;
            }
            *remaining -= 1;
            let element = self.get(index).unwrap();
            match element {
                Element::Value(kind, _) if !canvas_drawable_kind(kind) => return false,
                Element::List(nested) if !nested.probe_canvas_drawable(remaining) => return false,
                _ => {}
            }
        }
        true
    }

    fn visit_canvas_members(
        self,
        c: &Construction,
        remaining: &mut usize,
        visit: &mut impl FnMut(CanvasMember<'a>) -> std::ops::ControlFlow<()>,
        owns_text: bool,
    ) -> std::ops::ControlFlow<()> {
        use std::ops::ControlFlow;
        for i in 0..self.len() {
            if *remaining == 0 {
                return ControlFlow::Break(());
            }
            let slot = &self.slots[self.start as usize + i];
            // A restricted function in a list can have a kernel ID for
            // its evaluator without having a drawable of its own.
            let object = slot
                .object_id()
                .filter(|&id| slot.kind != Kind::Function || !c.label(id).starts_with('\0'));
            let cost = match slot.kind {
                _ if object.is_some() || !slot.is_defined() => 1,
                Kind::Conic | Kind::Function => CANVAS_PLOT_COST,
                Kind::Curve => CANVAS_CURVE_COST,
                Kind::Arc | Kind::Sector => CANVAS_OUTLINE_COST,
                Kind::Polygon | Kind::PolyLine => {
                    let edges = slot.vertices().map_or(0, <[_]>::len);
                    (CANVAS_OUTLINE_COST * edges.div_ceil(16).max(1)).min(MAX_OUTLINE_COST)
                }
                // Charge layout by source bytes, so a list of long strings
                // cannot send unbounded glyph work to one graphics frame.
                Kind::Text if owns_text => {
                    slot.text_value().map_or(1, |s| s.len().div_ceil(16).max(1))
                }
                _ => 1,
            };
            let Some(left) = remaining.checked_sub(cost) else {
                *remaining = 0;
                return ControlFlow::Break(());
            };
            *remaining = left;
            match self.get(i).unwrap() {
                Element::List(list) => {
                    list.visit_canvas_members(c, remaining, visit, owns_text && object.is_none())?
                }
                Element::Value(
                    Kind::Angle
                    | Kind::Point
                    | Kind::Vector
                    | Kind::Segment
                    | Kind::Line
                    | Kind::Ray
                    | Kind::Circle
                    | Kind::Conic
                    | Kind::Arc
                    | Kind::Sector
                    | Kind::Polygon
                    | Kind::PolyLine
                    | Kind::Function
                    | Kind::Curve,
                    value,
                ) if value.is_defined() => visit(CanvasMember {
                    object,
                    value,
                    slot,
                })?,
                Element::Value(
                    Kind::FunctionNVar
                    | Kind::Image
                    | Kind::ImplicitCurve
                    | Kind::Locus
                    | Kind::PenStroke
                    | Kind::PieChart
                    | Kind::Text,
                    value,
                ) if object.is_some() && value.is_defined() => visit(CanvasMember {
                    object,
                    value,
                    slot,
                })?,
                Element::Text(_) if owns_text || object.is_some() => visit(CanvasMember {
                    object,
                    value: Value::Text,
                    slot,
                })?,
                _ => {}
            }
        }
        ControlFlow::Continue(())
    }

    /// The original object when the element is a named geometry object.
    pub fn object(&self, k: usize) -> Option<Id> {
        (k < self.len())
            .then(|| self.slots[self.start as usize + k].object_id())
            .flatten()
    }

    /// Whether this member carries the geometry of an anonymous angle.
    pub fn has_angle_geometry(&self, k: usize) -> bool {
        k < self.len() && self.slots[self.start as usize + k].draws_angle()
    }

    /// The stored point value, including homogeneous coordinates.
    pub(crate) fn raw_point(&self, k: usize) -> Option<Value> {
        if k >= self.len() {
            return None;
        }
        let slot = &self.slots[self.start as usize + k];
        (slot.kind == Kind::Point).then_some(slot.value)
    }

    /// The construction object supplying the function at this list position.
    pub fn function_at(&self, k: usize) -> Option<Id> {
        if k >= self.len() {
            return None;
        }
        let slot = &self.slots[self.start as usize + k];
        (slot.kind == Kind::Function)
            .then(|| slot.object_id())
            .flatten()
    }

    /// The construction object an element of any kind copies, when it
    /// copies one (a function, a function of two variables, a curve).
    pub fn object_at(&self, k: usize) -> Option<Id> {
        if k >= self.len() {
            return None;
        }
        self.slots[self.start as usize + k].object_id()
    }

    /// Samples a function stored at this list position.
    pub fn function_sample_at(&self, c: &Construction, k: usize, x: f64) -> Option<f64> {
        if k >= self.len() {
            return None;
        }
        let slot = &self.slots[self.start as usize + k];
        match slot.extra.as_deref() {
            Some(SlotExtra::Polynomial(p)) => Some(p.value([x, f64::NAN, f64::NAN])),
            Some(SlotExtra::Function(f)) => Some(super::sample_entry(c, &f.0, x)),
            #[cfg(feature = "giac")]
            Some(SlotExtra::Giac(f)) => Some(f.value(x)),
            Some(SlotExtra::Image(image)) => c.image_function_sample(image, x),
            _ => c.function_value(self.function_at(k)?, x),
        }
    }

    /// Samples a two-variable function or inequality in the list.
    pub fn function_sample_xy_at(&self, c: &Construction, k: usize, x: f64, y: f64) -> Option<f64> {
        if let Some(entry) = self.function_tree_at(k) {
            let super::Node::SystemFunction(2, body) = entry.nodes[entry.root as usize] else {
                return None;
            };
            let meter = super::eval::Lists::new(Vec::new());
            let env = super::eval::Env::Pair(x, y);
            let ctx = super::eval::Ctx::<true> {
                meter: Some(&meter),
                ..super::eval::Ctx::new(c, entry, &env)
            };
            return Some(super::eval::system_locals(&ctx, body, 0, &[x, y]).num());
        }
        c.function_value_xy(self.object_at(k)?, x, y)
    }

    /// The classified conic stored at this list position.
    pub fn conic_at(&self, c: &Construction, k: usize) -> Option<ConicData> {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        slot.conic(c)
    }

    /// The part of a conic at this list position: the one its slot holds,
    /// or that of the named object.
    pub fn part_at(&self, c: &Construction, k: usize) -> Option<ArcData> {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        slot.part().copied().or_else(|| c.arc(slot.object_id()?))
    }

    /// Samples a curve stored at this list position: a named curve, or the
    /// image of a curve or of a function graph under the transformations of
    /// its list.
    pub fn curve_sample_at(&self, c: &Construction, k: usize, t: f64) -> Option<(f64, f64)> {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        if let Some(image) = slot.image() {
            let Value::Curve { start, end } = slot.value else {
                return None;
            };
            return crate::algo::curve::sample_image(c, image, start, end, t);
        }
        #[cfg(feature = "giac")]
        if let Some(SlotExtra::GiacCurve(coords)) = slot.extra.as_deref() {
            return Some((coords[0].value(t), coords[1].value(t)));
        }
        c.curve_sample(slot.object_id()?, t)
    }

    pub(crate) fn curve_image_at(&self, k: usize) -> Option<&'a Image> {
        (k < self.len())
            .then(|| &self.slots[self.start as usize + k])?
            .image()
    }

    /// The vertices of the polygon or polyline at this list position: those
    /// of its object, or of its image under the transformations of its list.
    pub fn vertices_at(&self, c: &Construction, k: usize) -> Option<Vec<Option<(f64, f64)>>> {
        Some(self.shape_vertices_at(c, k)?.collect())
    }

    pub(crate) fn shape_vertices_at<'b>(
        &self,
        c: &'b Construction,
        k: usize,
    ) -> Option<crate::algo::polygon::Vertices<'b>>
    where
        'a: 'b,
    {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        if let Some(vertices) = slot.vertices() {
            return Some(crate::algo::polygon::Vertices::copied(c, vertices));
        }
        match (slot.image(), slot.object_id()) {
            (Some(image), _) => crate::algo::polygon::image_shape_vertices(c, image),
            (None, Some(id)) => Some(c.vertices(id)),
            (None, None) => None,
        }
    }

    pub(crate) fn function_tree_at(&self, k: usize) -> Option<&'a super::Entry> {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        slot.function_tree()
    }

    /// The coefficients and equation form of an implicit curve element.
    pub fn implicit_at(
        &self,
        c: &'a Construction,
        k: usize,
    ) -> Option<(&'a [Vec<f64>], bool, String)> {
        let slot = (k < self.len()).then(|| &self.slots[self.start as usize + k])?;
        let coefficients = match slot.extra.as_deref() {
            Some(SlotExtra::Implicit(coefficients)) => Some(coefficients),
            #[cfg(feature = "giac")]
            Some(SlotExtra::GiacImplicit(coefficients, _)) => Some(coefficients),
            _ => None,
        };
        if let Some(coefficients) = coefficients {
            let equation = super::equation::implicit::raw_equation(coefficients, |n| n.to_string());
            return Some((coefficients, false, equation));
        }
        let id = slot.object_id()?;
        let user = c.equation_form(id) == Some(&crate::kernel::EquationForm::User);
        Some((
            c.implicit_coefficients(id)?,
            user,
            c.formatted_equation(id)?,
        ))
    }

    /// Algebra text displayed for an inline polynomial or CAS result.
    pub fn symbolic_at(&self, k: usize) -> Option<String> {
        if k >= self.len() {
            return None;
        }
        let slot = &self.slots[self.start as usize + k];
        match slot.extra.as_deref()? {
            SlotExtra::Polynomial(value) => Some(super::cas::print_poly(value)),
            SlotExtra::Symbolic(text) => Some(text.clone()),
            SlotExtra::Implicit(coefficients) => {
                Some(super::equation::implicit::raw_equation(coefficients, |n| {
                    n.to_string()
                }))
            }
            #[cfg(feature = "giac")]
            SlotExtra::Giac(f) => Some(f.text().to_string()),
            #[cfg(feature = "giac")]
            SlotExtra::GiacCurve(coords) => {
                Some(format!("({}, {})", coords[0].text(), coords[1].text()))
            }
            #[cfg(feature = "giac")]
            SlotExtra::GiacConic(_, text) | SlotExtra::GiacImplicit(_, text)
                if slot.value.is_defined() =>
            {
                Some(text.clone())
            }
            _ => None,
        }
    }

    /// The raw numeric field read by GgbMat, including NaN and infinity.
    pub(crate) fn numeric_cell(&self, k: usize) -> Option<f64> {
        if k >= self.len() {
            return None;
        }
        self.slots[self.start as usize + k].numeric_cell()
    }

    /// The elements in order.
    pub fn iter(&self) -> impl Iterator<Item = Element<'a>> + 'a {
        let list = *self;
        (0..list.len()).filter_map(move |k| list.get(k))
    }
}

#[cfg(test)]
mod dilation_tests {
    #[test]
    fn a_dilated_conic_slot_holds_the_transformed_record() {
        let c = crate::script::load(
            "A = (1, 1)\nF = (0, 2)\ng: y = 0\np = Parabola(F, g)\n\
             n = 2\nq = Dilate(p, n, A)\nl = Dilate({p}, n, A)",
        )
        .unwrap();
        let list = c.elements(c.id("l").unwrap()).unwrap();
        let record = list.slots[0].conic(&c).unwrap();
        assert!(record.same(&c.conic(c.id("q").unwrap()).unwrap()));
    }
}

#[cfg(test)]
mod matrix_image_tests {
    use super::Element;
    use crate::kernel::{Construction, Kind, Value};

    /// `transformList` of `AlgoApplyMatrix`: a curve leaf and a graph leaf
    /// hold the image expressions of the direct form, the graph as a curve
    /// over the view.
    #[test]
    fn apply_matrix_on_a_list_images_its_curve_and_graph_leaves() {
        let mut c = crate::script::load(
            "n = 2\nc = Curve(t, sqrt(t), t, -1, 1)\nf(x) = x^2\nl = {c, f}\n\
             w = ApplyMatrix({{1, 0}, {0, n}}, l)\n\
             v = ApplyMatrix({{0, 1}, {1, n}}, {f, c})\n\
             d = ApplyMatrix({{1, 0}, {0, n}}, c)\n\
             e = ApplyMatrix({{1, 0}, {0, n}}, f)\n\
             g = ApplyMatrix({{0, 1}, {1, n}}, f)\n\
             h = ApplyMatrix({{0, 1}, {1, n}}, c)",
        )
        .unwrap();
        let same = |a: (f64, f64), b: (f64, f64)| {
            let close = |x: f64, y: f64| x == y || x.is_nan() && y.is_nan();
            close(a.0, b.0) && close(a.1, b.1)
        };
        let direct = |c: &Construction, label: &str, t: f64| {
            let id = c.id(label).unwrap();
            (c.value(id), c.curve_sample(id, t).unwrap())
        };
        for (name, labels) in [("w", ["d", "e"]), ("v", ["g", "h"])] {
            let list = c.elements(c.id(name).unwrap()).unwrap();
            assert_eq!(list.len(), 2);
            for (k, label) in labels.into_iter().enumerate() {
                let (value, sample) = direct(&c, label, -0.75);
                assert!(
                    matches!(list.get(k), Some(Element::Value(Kind::Curve, v)) if v == value),
                    "{name} {label}"
                );
                let got = list.curve_sample_at(&c, k, -0.75);
                assert!(
                    got.is_some_and(|got| same(got, sample)),
                    "{name} {label}: {got:?}"
                );
            }
        }
        // an entry of 0 leaves no product, so the image is finite where the
        // second coordinate is NaN, in the list as in the direct image
        c.set_number(c.id("n").unwrap(), 0.0).unwrap();
        let w = c.elements(c.id("w").unwrap()).unwrap();
        let (value, sample) = direct(&c, "d", -0.75);
        assert!(matches!(w.get(0), Some(Element::Value(Kind::Curve, v)) if v == value));
        let got = w.curve_sample_at(&c, 0, -0.75);
        assert!(got.is_some_and(|got| same(got, sample)));
        assert_eq!(sample, (-0.75, 0.0));
    }

    /// A matrix that is not square of size 2 or 3 leaves every image leaf
    /// undefined.
    #[test]
    fn apply_matrix_on_a_list_leaves_undefined_images_undefined() {
        let c = crate::script::load(
            "c = Curve(t, t, t, -1, 1)\nf(x) = x^2\n\
             w = ApplyMatrix({{1, 0, 0}, {0, 1}}, {c, f})",
        )
        .unwrap();
        let w = c.elements(c.id("w").unwrap()).unwrap();
        assert_eq!(w.len(), 2);
        assert!(w
            .iter()
            .all(|e| matches!(e, Element::Value(Kind::Curve, Value::Undefined))));
    }
}

#[cfg(test)]
#[test]
fn canvas_list_scan_has_shared_and_per_list_limits() {
    let c = crate::script::load("l = Sequence((k, 0), k, 1, 5000)").unwrap();
    let list = c.elements(c.id("l").unwrap()).unwrap();
    let mut remaining = 300;
    let mut visited = 0;
    for _ in 0..2 {
        list.canvas_members(&c, &mut remaining, |_| {
            visited += 1;
            std::ops::ControlFlow::Continue(())
        });
    }
    assert_eq!(remaining, 0);
    assert_eq!(visited, 300);
    let mut remaining = MAX_CANVAS_LIST_ITEMS + 44;
    list.canvas_members(&c, &mut remaining, |_| std::ops::ControlFlow::Continue(()));
    assert_eq!(remaining, 44);
}

#[cfg(test)]
#[test]
fn an_uncached_canvas_list_pays_for_its_visits_or_for_its_probe() {
    let c = Construction::new();
    for (kind, mut left, expected_visits) in [
        (Kind::Point, 0, 0),
        (Kind::Point, 1, 1),
        (Kind::Number, 1, 0),
    ] {
        let slots = [Slot::coords(kind, 0.0, 0.0)];
        let list = List::new(&slots, 1);
        let mut visits = 0;
        list.canvas_members(&c, &mut left, |_| {
            visits += 1;
            std::ops::ControlFlow::Break(())
        });
        assert_eq!(left, 0);
        assert_eq!(visits, expected_visits);
    }
}

#[cfg(test)]
#[test]
fn canvas_list_checks_eligibility_beyond_the_drawn_prefix() {
    let c = crate::script::load(
        "L = Append(Sequence((k, 0), k, 1, 5000), 7)\nM = Join({7}, Sequence((k, 0), k, 1, 5000))",
    )
    .unwrap();
    for label in ["L", "M"] {
        let mut remaining = MAX_FRAME_CANVAS_LIST_ITEMS;
        c.elements(c.id(label).unwrap())
            .unwrap()
            .canvas_members(&c, &mut remaining, |_| {
                panic!("{label} is not drawable");
            });
    }
}

#[cfg(test)]
mod image_tests {
    use super::Element;
    use crate::kernel::{Construction, Kind, Value};
    use crate::script;

    const TRIANGLE: &str = "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\np = Polygon(A, B, C)\n";

    fn vertices(list: crate::expr::List<'_>, c: &Construction, k: usize) -> Vec<(f64, f64)> {
        list.vertices_at(c, k)
            .unwrap()
            .into_iter()
            .map(|v| v.unwrap())
            .collect()
    }

    fn listed(c: &Construction, label: &str, k: usize) -> Vec<(f64, f64)> {
        vertices(c.elements(c.id(label).unwrap()).unwrap(), c, k)
    }

    /// `transformList` of a polygon: the leaf is the image of the named
    /// polygon, read again whenever the polygon moves, with the area of its
    /// points. A factor of zero collapses it and a negative one reflects it.
    #[test]
    fn a_dilated_polygon_leaf_is_an_image_of_the_polygon() {
        let mut c = script::load(&format!(
            "{TRIANGLE}S = (1, 1)\nn = 2\nw = Dilate({{p}}, n, S)\nd = Element(w, 1)\nar = Area(d)"
        ))
        .unwrap();
        let (w, d, ar) = (c.id("w").unwrap(), c.id("d").unwrap(), c.id("ar").unwrap());
        assert!(matches!(
            c.elements(w).unwrap().get(0),
            Some(Element::Value(Kind::Polygon, _))
        ));
        // S + n (P - S) for every vertex P
        assert_eq!(listed(&c, "w", 0), [(-1.0, -1.0), (3.0, -1.0), (-1.0, 3.0)]);
        assert_eq!(
            (c.kind(d), c.value(ar)),
            (Kind::Polygon, Value::Number(8.0))
        );
        // the image follows the vertices of the polygon
        c.move_point(c.id("B").unwrap(), 0.0, 3.0).unwrap();
        assert_eq!(listed(&c, "w", 0), [(-1.0, -1.0), (-1.0, 5.0), (-1.0, 3.0)]);
        for (factor, expected) in [
            (0.0, vec![(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)]),
            (-1.0, vec![(2.0, 2.0), (2.0, -1.0), (2.0, 0.0)]),
            (0.5, vec![(0.5, 0.5), (0.5, 2.0), (0.5, 1.5)]),
        ] {
            c.set_number(c.id("n").unwrap(), factor).unwrap();
            assert_eq!(listed(&c, "w", 0), expected, "{factor}");
            let area = c.value(d);
            assert!(
                matches!(
                    c.elements(w).unwrap().get(0),
                    Some(Element::Value(Kind::Polygon, value)) if value == area
                ),
                "{factor}"
            );
        }
        // the centre moves the image
        c.move_point(c.id("S").unwrap(), 4.0, 0.0).unwrap();
        assert_eq!(listed(&c, "w", 0), [(2.0, 0.0), (2.0, 1.5), (2.0, 1.0)]);
    }

    /// An undefined factor leaves the polygon leaf and its copy undefined,
    /// and they come back; the curve leaf keeps its range.
    #[test]
    fn an_undefined_factor_leaves_the_polygon_leaf_undefined() {
        let mut c = script::load(&format!(
            "{TRIANGLE}k = Curve(t, t^2, t, 0, 1)\nu = 2\nn = If(u > 0, u, ?)\n\
             w = Dilate({{p, k}}, n)\nd = Element(w, 1)\nar = Area(d)"
        ))
        .unwrap();
        let (w, d, ar) = (c.id("w").unwrap(), c.id("d").unwrap(), c.id("ar").unwrap());
        assert_eq!(c.value(ar), Value::Number(8.0));
        c.set_number(c.id("u").unwrap(), 0.0).unwrap();
        let list = c.elements(w).unwrap();
        assert!(matches!(
            list.get(0),
            Some(Element::Value(Kind::Polygon, Value::Undefined))
        ));
        assert_eq!(
            (c.value(d), c.value(ar)),
            (Value::Undefined, Value::Undefined)
        );
        assert!(matches!(
            list.get(1),
            Some(Element::Value(Kind::Curve, Value::Curve { .. }))
        ));
        c.set_number(c.id("u").unwrap(), 1.0).unwrap();
        assert_eq!(c.value(ar), Value::Number(2.0));
        assert_eq!(listed(&c, "w", 0), [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)]);
    }

    /// A curve leaf keeps the parameter range of its curve and maps its
    /// coordinates; a function leaf stays a function and is undefined at a
    /// factor of zero, as the direct forms are.
    #[test]
    fn dilated_curve_and_function_leaves_sample_like_the_direct_forms() {
        let c = script::load(
            "k = Curve(t, t^2, t, 0, 1)\nf(x) = x^2\nS = (1, 1)\nn = 2\n\
             w = Dilate({k, f}, n, S)\nd = Dilate(k, n, S)\ng = Dilate(f, n, S)",
        )
        .unwrap();
        let (list, direct) = (c.elements(c.id("w").unwrap()).unwrap(), c.id("d").unwrap());
        assert!(matches!(
            list.get(0),
            Some(Element::Value(
                Kind::Curve,
                Value::Curve {
                    start: 0.0,
                    end: 1.0
                }
            ))
        ));
        for t in [0.0, 0.25, 0.5, 1.0] {
            assert_eq!(
                list.curve_sample_at(&c, 0, t),
                c.curve_sample(direct, t),
                "{t}"
            );
        }
        assert!(matches!(
            list.get(1),
            Some(Element::Value(Kind::Function, Value::Function))
        ));
        for x in [-8.0, -0.5, 0.0, 0.5, 2.0, 8.0] {
            assert_eq!(
                list.function_sample_at(&c, 1, x),
                c.function_value(c.id("g").unwrap(), x),
                "{x}"
            );
        }
        let mut c = script::load(
            "k = Curve(t, t^2, t, 0, 1)\nf(x) = x^2\nn = 2\nw = Dilate({k, f}, n)\n\
             u = ApplyMatrix({{2, 0}, {0, 3}}, w)",
        )
        .unwrap();
        // the matrix is applied to the image of the dilation
        assert_eq!(
            c.elements(c.id("u").unwrap())
                .unwrap()
                .curve_sample_at(&c, 0, 0.5),
            Some((2.0, 1.5))
        );
        c.set_number(c.id("n").unwrap(), 0.0).unwrap();
        let w = c.elements(c.id("w").unwrap()).unwrap();
        assert!(matches!(
            w.get(1),
            Some(Element::Value(Kind::Function, Value::Undefined))
        ));
        assert_eq!(w.curve_sample_at(&c, 0, 0.5), Some((0.0, 0.0)));
        assert_eq!(
            c.elements(c.id("u").unwrap())
                .unwrap()
                .curve_sample_at(&c, 0, 0.5),
            Some((0.0, 0.0))
        );
    }

    /// A polygon leaf under a matrix, and the transformations of a list
    /// chained: `Dilate` of an `ApplyMatrix` list and the other way round.
    #[test]
    fn matrix_images_of_polygons_chain_with_dilations() {
        let mut c = script::load(&format!(
            "{TRIANGLE}n = 2\nm = {{{{1, 0}}, {{0, 2}}}}\nv = Dilate({{p}}, n)\n\
             w = ApplyMatrix(m, v)\nu = Dilate(w, n, A)\nd = Element(u, 1)"
        ))
        .unwrap();
        assert_eq!(listed(&c, "u", 0), [(0.0, 0.0), (8.0, 0.0), (0.0, 16.0)]);
        c.move_point(c.id("B").unwrap(), 1.0, 1.0).unwrap();
        let moved = [(0.0, 0.0), (4.0, 8.0), (0.0, 16.0)];
        assert_eq!(listed(&c, "u", 0), moved);
        let copy: Vec<_> = c.vertices(c.id("d").unwrap()).map(|v| v.unwrap()).collect();
        assert_eq!(copy, moved);
        c.set_number(c.id("n").unwrap(), 0.5).unwrap();
        assert_eq!(listed(&c, "u", 0), [(0.0, 0.0), (0.25, 0.5), (0.0, 1.0)]);
        let c = script::load(&format!(
            "{TRIANGLE}m = {{{{2, 0}}, {{0, 3}}}}\nw = ApplyMatrix(m, {{p}})\nu = Dilate(w, 2, A)"
        ))
        .unwrap();
        assert_eq!(listed(&c, "w", 0), [(0.0, 0.0), (4.0, 0.0), (0.0, 6.0)]);
        assert_eq!(listed(&c, "u", 0), [(0.0, 0.0), (8.0, 0.0), (0.0, 12.0)]);
    }

    /// A chain of transformations longer than `MAX_IMAGE_TRANSFORMS` leaves
    /// the image undefined, instead of sampling through an unbounded
    /// recursion; the lists before the bound follow their source.
    #[test]
    fn a_chain_of_list_transformations_is_bounded() {
        let mut source = format!("{TRIANGLE}l0 = {{p}}\n");
        for k in 1..=70 {
            source.push_str(&format!("l{k} = Dilate(l{}, 2)\n", k - 1));
        }
        let mut c = script::load(&source).unwrap();
        let defined = |c: &Construction, k: usize| {
            let list = c.elements(c.id(&format!("l{k}")).unwrap()).unwrap();
            matches!(
                list.get(0),
                Some(Element::Value(Kind::Polygon, Value::Polygon { .. }))
            )
        };
        for k in [1, 64] {
            assert!(defined(&c, k), "l{k}");
        }
        for k in [65, 70] {
            assert!(!defined(&c, k), "l{k}");
        }
        // the last chained image follows the polygon, as the first does
        c.move_point(c.id("B").unwrap(), 1.0, 1.0).unwrap();
        assert_eq!(
            listed(&c, "l64", 0),
            [
                (0.0, 0.0),
                (2.0f64.powi(64), 2.0f64.powi(64)),
                (0.0, 2.0f64.powi(65))
            ]
        );
    }

    /// `GeoList.setUndefined` keeps the elements of a list, undefined: a
    /// transformation of it keeps its shape, nested lists included, and
    /// the elements come back.
    #[test]
    fn an_undefined_source_list_keeps_its_shape_under_a_transformation() {
        let mut c = script::load(
            "A = (1, 2)\nB = (3, 5)\nt = 2\nL = If(t > 1, {{A}, {B}}, ?)\n\
             M = Dilate(L, 2)\nN = ApplyMatrix({{2, 0}, {0, 2}}, L)",
        )
        .unwrap();
        let shape = |c: &Construction, label: &str| -> Vec<String> {
            c.elements(c.id(label).unwrap())
                .unwrap()
                .iter()
                .map(|e| match e {
                    Element::List(inner) => {
                        format!("[{:?}]", inner.iter().collect::<Vec<_>>())
                    }
                    other => format!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            shape(&c, "M"),
            [
                "[[Value(Point, Point { x: 2.0, y: 4.0 })]]",
                "[[Value(Point, Point { x: 6.0, y: 10.0 })]]"
            ]
        );
        c.set_number(c.id("t").unwrap(), 1.0).unwrap();
        assert_eq!(c.value(c.id("L").unwrap()), Value::Undefined);
        for label in ["M", "N"] {
            assert_eq!(
                shape(&c, label),
                ["[[Value(Point, Undefined)]]"; 2],
                "{label}"
            );
        }
        c.set_number(c.id("t").unwrap(), 2.0).unwrap();
        let m = c.elements(c.id("M").unwrap()).unwrap();
        let Some(Element::List(first)) = m.get(0) else {
            panic!("a nested list");
        };
        assert!(matches!(
            first.get(0),
            Some(Element::Value(Kind::Point, Value::Point { x: 2.0, y: 4.0 }))
        ));
    }

    /// `AlgoListElement` copies the selected element: a curve, a function or
    /// a polygon, of the class it had when it was made. The copy follows
    /// the list, and an element of another class leaves it undefined.
    #[test]
    fn element_copies_follow_the_list() {
        let mut c = script::load(
            "a = 1\nk = Curve(t, t^2 + a, t, 0, 1)\nf(x) = x^2\nl = {k, f}\n\
             d = Element(l, 1)\ne = Element(l, 2)\nP = Point(d, 0.25)\nr = e(2)\n\
             n = 2\nw = Dilate(l, n)\nu = Element(w, 1)\nQ = Point(u, 0.25)\n\
             h = Last(w)\ns = Element(h, 1)\nt = s(3)",
        )
        .unwrap();
        let value = |c: &Construction, label: &str| c.value(c.id(label).unwrap());
        assert_eq!(c.kind(c.id("d").unwrap()), Kind::Curve);
        assert_eq!(c.kind(c.id("e").unwrap()), Kind::Function);
        assert_eq!(value(&c, "P"), Value::Point { x: 0.25, y: 1.0625 });
        assert_eq!(value(&c, "r"), Value::Number(4.0));
        assert_eq!(value(&c, "Q"), Value::Point { x: 0.5, y: 2.125 });
        assert_eq!(value(&c, "t"), Value::Number(4.5));
        c.set_number(c.id("a").unwrap(), 3.0).unwrap();
        assert_eq!(value(&c, "P"), Value::Point { x: 0.25, y: 3.0625 });
        c.set_number(c.id("n").unwrap(), 3.0).unwrap();
        assert_eq!(value(&c, "Q"), Value::Point { x: 0.75, y: 9.1875 });
        let mut c = script::load(&format!(
            "{TRIANGLE}l = {{p}}\ni = 1\nd = Element(l, i)\nar = Area(d)\n\
             k = Curve(t, t, t, 0, 1)\nw = Dilate({{p, k}}, 2)\nu = Element(w, i)\nau = Area(u)"
        ))
        .unwrap();
        assert_eq!(c.kind(c.id("d").unwrap()), Kind::Polygon);
        assert_eq!(value(&c, "au"), Value::Number(8.0));
        c.set_number(c.id("i").unwrap(), 2.0).unwrap();
        assert_eq!(value(&c, "d"), Value::Undefined);
        assert_eq!(value(&c, "ar"), Value::Undefined);
        // the polygon copy keeps its class: the curve at index 2 does not fit it
        assert_eq!(value(&c, "u"), Value::Undefined);
        c.set_number(c.id("i").unwrap(), 1.0).unwrap();
        assert_eq!(value(&c, "au"), Value::Number(8.0));
        c.move_point(c.id("B").unwrap(), 1.0, 1.0).unwrap();
        assert_eq!(value(&c, "ar"), Value::Number(1.0));
    }

    /// A copy of a copy takes over what that one holds, so a long chain is
    /// read in one step; only the transformations of a chain are bounded.
    #[test]
    fn a_chain_of_element_copies_is_read_in_one_step() {
        let chain = |base: &str, list: &str, links: usize, use_: &str| {
            let mut source = format!("o = 1\n{base}\n");
            for k in 1..=links {
                let list = list.replace('%', &format!("d{}", k - 1));
                source.push_str(&format!("l{k} = {list}\nd{k} = Element(l{k}, 1)\n"));
            }
            source.push_str(&use_.replace('%', &format!("d{links}")));
            let c = script::load(&source).unwrap();
            c.value(c.id("res").unwrap())
        };
        let polygon = format!("{TRIANGLE}d0 = Polygon(A, B, C)");
        for (base, use_, expected) in [
            (
                "d0 = Curve(t, t^2, t, 0, 1)",
                "res = Point(%, 0.5)",
                Value::Point { x: 0.5, y: 0.25 },
            ),
            ("d0(x) = x^2", "res = %(2)", Value::Number(4.0)),
            (polygon.as_str(), "res = Area(%)", Value::Number(2.0)),
        ] {
            assert_eq!(chain(base, "{%}", 1500, use_), expected, "{base}");
            assert_eq!(chain(base, "Dilate({%}, 1)", 64, use_), expected, "{base}");
            let past = chain(base, "Dilate({%}, 1)", 1500, use_);
            assert_eq!(past, Value::Undefined, "{base}");
        }
        // direct images between the copies end within the depth of a curve
        let mut source = "o = 1\nd0 = Curve(t, t^2, t, 0, 1)\n".to_string();
        for k in 1..=300 {
            let last = k - 1;
            source.push_str(&format!(
                "c{k} = Dilate(d{last}, o)\nl{k} = Dilate({{c{k}}}, 1)\nd{k} = Element(l{k}, 1)\n"
            ));
        }
        source.push_str("res = Point(d300, 0.5)\nmid = Point(d5, 0.5)");
        let c = script::load(&source).unwrap();
        assert_eq!(c.value(c.id("res").unwrap()), Value::Undefined);
        assert_eq!(
            c.value(c.id("mid").unwrap()),
            Value::Point { x: 0.5, y: 0.25 }
        );
    }

    /// The copy of a function is read wherever the function is: its roots,
    /// its derivative, its text, and the type of its values.
    #[test]
    fn a_copied_function_is_read_as_its_source() {
        for commands in [
            "n = Root(d, -3, 0)",
            "n = Extremum(d)",
            "n = Tangent(1, d)",
            "n = Length(d, 0, 1)",
            "n = Degree(d)",
            "n = Integral(d, 0, 1)",
            "n = Curvature((1, 0), d)",
            "g = Derivative(d)\nn = Extremum(d)",
            "h(x) = d(x) + d(2)\nn = h(3)",
        ] {
            let direct = script::load(&format!("d(x) = x^2 - 1\n{commands}")).unwrap();
            let copy = script::load(&format!(
                "f(x) = x^2 - 1\nl = {{f}}\nd = Element(l, 1)\n{commands}"
            ))
            .unwrap();
            let value = |c: &Construction| c.value(c.id("n").unwrap());
            assert!(value(&direct).is_defined(), "{commands}");
            assert_eq!(value(&copy), value(&direct), "{commands}");
        }
        let c = script::load(
            "f(x) = x > 2\nl = {f}\nd = Element(l, 1)\nb = d(3)\n\
             g(x) = x^2 - 1\nm = {g}\ne = Element(m, 1)\ns = \"\" + e\n\
             k = Dilate(m, 2)\nu = Element(k, 1)\nzero = u(2)",
        )
        .unwrap();
        assert_eq!(c.value(c.id("b").unwrap()), Value::Bool(true));
        assert_eq!(c.text(c.id("s").unwrap()), Some("x² - 1"));
        assert_eq!(c.value(c.id("zero").unwrap()), Value::Number(0.0));
        // an image of a function without an expression tree is sampled
        let c = script::load(
            "f(x) = x^2\ng = Derivative(f)\nl = Dilate({g}, 2)\nd = Element(l, 1)\nq = d(3)",
        )
        .unwrap();
        assert_eq!(c.value(c.id("q").unwrap()), Value::Number(6.0));
    }

    /// Functions that apply the copies of one another are bounded as if
    /// they applied the functions themselves.
    #[test]
    fn applied_copies_count_the_functions_of_their_list() {
        let mut source = "f0(x) = x + 1\nl0 = {f0}\ne0 = Element(l0, 1)\n".to_string();
        for k in 1..60 {
            let last = k - 1;
            source.push_str(&format!(
                "f{k}(x) = e{last}(x) + e{last}(x)\nl{k} = {{f{k}}}\ne{k} = Element(l{k}, 1)\n"
            ));
        }
        let Err(error) = script::load(&source) else {
            panic!("the cost of the copies is not bounded");
        };
        assert_eq!(error.message, "the expression is too large to evaluate");
    }
}

#[cfg(test)]
mod angle_style_tests {
    use super::{Element, Kind, Value};
    use crate::kernel::appearance::{SavedTag, SavedTags};

    #[test]
    fn list_angle_style_updates_anonymous_angles_and_their_dependents() {
        let mut c = crate::script::load(
            "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\na = 45°\n\
             L = {45°, a, Angle(A, B, C)}\nn = Element(L, 1)\nm = Element(L, 3)",
        )
        .unwrap();
        let id = c.id("L").unwrap();
        let check = |c: &crate::Construction, first: f64, third: f64| {
            let list = c.elements(id).unwrap();
            assert!(list.has_angle_geometry(2));
            assert!(!list.has_angle_geometry(0));
            assert!(!list.has_angle_geometry(3));
            for (k, degrees) in [first, 45.0, third].into_iter().enumerate() {
                let Some(Element::Value(Kind::Angle, Value::Number(v))) = list.get(k) else {
                    panic!("expected an angle at {k}");
                };
                assert!((v.to_degrees() - degrees).abs() < 1e-9, "{k}: {v}");
            }
            for (name, degrees) in [("n", first), ("m", third), ("a", 45.0)] {
                let Value::Number(v) = c.value(c.id(name).unwrap()) else {
                    panic!("expected a number for {name}");
                };
                assert!((v.to_degrees() - degrees).abs() < 1e-9, "{name}: {v}");
            }
        };
        check(&c, 45.0, 90.0);
        let mut style = c.appearance(id).clone();
        style.saved_tags = Some(SavedTags {
            class: "list".into(),
            tags: vec![SavedTag {
                name: "angleStyle".into(),
                attributes: vec![["val".into(), "2".into()]],
                ..Default::default()
            }],
        });
        c.set_appearance(id, style.clone()).unwrap();
        check(&c, 315.0, 270.0);
        c.move_point(c.id("C").unwrap(), 1.0, 1.0).unwrap();
        check(&c, 315.0, 315.0);
        style
            .file_tags
            .insert("angleStyle".into(), vec![("val".into(), "1".into())]);
        c.set_appearance(id, style).unwrap();
        check(&c, 45.0, 45.0);
    }

    #[test]
    fn list_angle_style_preserves_default_and_named_sublists() {
        let mut c = crate::script::load("P = {450°}\nL = {{450°}, P}").unwrap();
        let id = c.id("L").unwrap();
        let mut style = c.appearance(id).clone();
        style.saved_tags = Some(SavedTags {
            class: "list".into(),
            tags: vec![SavedTag {
                name: "angleStyle".into(),
                attributes: vec![["val".into(), "0".into()]],
                ..Default::default()
            }],
        });
        let check = |c: &crate::Construction, first: f64| {
            let list = c.elements(id).unwrap();
            for (k, degrees) in [first, 450.0].into_iter().enumerate() {
                let Some(Element::List(nested)) = list.get(k) else {
                    panic!("expected a list at {k}");
                };
                let Some(Element::Value(Kind::Angle, Value::Number(v))) = nested.get(0) else {
                    panic!("expected an angle at {k}");
                };
                assert!((v.to_degrees() - degrees).abs() < 1e-9, "{k}: {v}");
            }
        };
        c.set_appearance(id, style.clone()).unwrap();
        check(&c, 450.0);
        style.saved_tags.as_mut().unwrap().tags.push(SavedTag {
            name: "forceReflexAngle".into(),
            attributes: vec![["val".into(), "true".into()]],
            ..Default::default()
        });
        c.set_appearance(id, style).unwrap();
        check(&c, 270.0);
        c.set_appearance(id, Default::default()).unwrap();
        check(&c, 450.0);
    }
}

#[cfg(test)]
#[test]
fn canvas_list_text_charges_bytes_and_leaves_named_lists_to_their_own_drawable() {
    let c = crate::script::load(
        r#"P = {"Named sublist"}
L = {P, {"Anonymous sublist"}}"#,
    )
    .unwrap();
    let list = c.elements(c.id("L").unwrap()).unwrap();
    let mut left = 5;
    let mut seen = Vec::new();
    assert!(list.canvas_members(&c, &mut left, |member| {
        seen.push(member.text().unwrap().to_owned());
        std::ops::ControlFlow::Continue(())
    }));
    assert_eq!(seen, ["Anonymous sublist"]);
    assert_eq!(left, 0);
}

/// Whether the members can be drawn is found out before the visits and takes
/// none of them. A polygon with many vertices has a highest price.
#[cfg(test)]
#[test]
fn a_long_list_visits_as_many_members_as_it_has_units() {
    let visited = |script: &str| {
        let c = crate::script::load(script).unwrap();
        let list = c.elements(c.id("l").unwrap()).unwrap();
        let mut left = MAX_FRAME_CANVAS_LIST_ITEMS;
        let mut visits = 0;
        list.canvas_members(&c, &mut left, |_| {
            visits += 1;
            std::ops::ControlFlow::Continue(())
        });
        visits
    };
    for n in [2048, 2049, 4096, 5000, 20_000] {
        let circles = format!("l = Sequence(Circle((k / {n}, 0), 0.1), k, 1, {n})");
        assert_eq!(visited(&circles), n.min(MAX_CANVAS_LIST_ITEMS), "{n}");
    }
    let polygons = "l = Sequence(Polygon((k / 4, 0), (k / 4 + 0.0005, 0), 1000), k, 1, 40)";
    assert_eq!(visited(polygons), 40);
    let polygons = "l = Sequence(Polygon((k / 4, 0), (k / 4 + 0.0005, 0), 72), k, 1, 256)";
    assert_eq!(visited(polygons), 256);
}
