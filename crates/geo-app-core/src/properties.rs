// Property eligibility, order, and ranges follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/PropertiesPanelD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/properties/SliderPropertiesPanelD.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/LineStyleModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/LayerModel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Inspector tabs and the selection captured when the inspector opens.

use crate::workbench::Workbench;
use geo_kernel::kernel::image::ImagePlacement;
use geo_kernel::{Construction, Def, Id, Kind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Basic,
    Color,
    Style,
    Position,
    Advanced,
    Scripting,
}

impl Tab {
    pub const ALL: [Self; 6] = [
        Self::Basic,
        Self::Color,
        Self::Style,
        Self::Position,
        Self::Advanced,
        Self::Scripting,
    ];
}

pub const MAX_EDIT_TARGETS: usize = 512;

pub struct Dialog {
    pub tab: Tab,
    pub draft: Option<(Field, String)>,
    pub fields: Vec<Field>,
    pub error: Option<EditError>,
    targets: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    SelectionTooLarge,
    MissingTarget,
    InvalidValue,
}

impl Dialog {
    pub fn open(wb: &Workbench, ids: impl IntoIterator<Item = Id>) -> Option<Self> {
        let c = wb.construction();
        let mut ids: Vec<_> = ids.into_iter().take(MAX_EDIT_TARGETS + 1).collect();
        if ids.is_empty() || ids.iter().any(|&id| !c.exists(id)) {
            return None;
        }
        let error = (ids.len() > MAX_EDIT_TARGETS).then_some(EditError::SelectionTooLarge);
        ids.sort_unstable();
        ids.dedup();
        let fields = if error.is_some() {
            Vec::new()
        } else {
            Field::ALL
                .iter()
                .copied()
                .filter(|&field| wb.offers(field, &ids))
                .filter(|&field| {
                    ids.iter().all(|&id| {
                        field.supports_with(c, wb.saved_style(c.label(id)), id)
                            && wb.offers_to(field, id)
                    })
                })
                .collect()
        };
        Some(Self {
            tab: Tab::Basic,
            draft: None,
            fields,
            error,
            targets: ids.into_iter().map(|id| c.label(id).to_owned()).collect(),
        })
    }

    pub fn primary(&self) -> &str {
        &self.targets[0]
    }

    pub fn refresh_fields(&mut self, c: &Construction) {
        self.refresh_with(c, &crate::style::ImportedStyles::new());
    }

    /// As `refresh_fields`, with the presentation the document's file
    /// saved: what a fill shows depends on it.
    pub fn refresh_with(&mut self, c: &Construction, saved: &crate::style::ImportedStyles) {
        if self.targets.len() <= MAX_EDIT_TARGETS {
            let single = self.targets.len() == 1;
            let offered = |field: Field| {
                (!field.is_location() || self.fields.contains(&field))
                    && (single
                        || !matches!(field, Field::Name | Field::Definition | Field::TextContent))
            };
            self.fields = Field::ALL
                .iter()
                .copied()
                .filter(|&field| offered(field))
                .filter(|&field| {
                    self.targets.iter().all(|label| {
                        c.id(label).is_some_and(|id| {
                            field.supports_with(c, saved.get(label.as_str()).map(AsRef::as_ref), id)
                        })
                    })
                })
                .collect();
        }
    }

    pub fn targets(&self) -> &[String] {
        &self.targets
    }

    /// The name field gave the one object of the window the name `label`.
    pub fn retarget(&mut self, label: &str) {
        if let [target] = self.targets.as_mut_slice() {
            label.clone_into(target);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Input {
    Check,
    Choice(&'static [&'static str]),
    Integer(i32, i32),
    Number(f64, f64),
    Text,
    Color,
}

macro_rules! fields {
    ($($name:ident, $tab:ident, $label:literal, $input:expr;)*) => {
        #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
        pub enum Field { $($name,)* }

        impl Field {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            pub fn tab(self) -> Tab {
                match self { $(Self::$name => Tab::$tab,)* }
            }

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)* }
            }

            pub fn input(self) -> Input {
                match self { $(Self::$name => $input,)* }
            }
        }
    };
}

/// The fill with a picture. A command or a file gives it: the dialog has no
/// way to choose the picture.
pub const IMAGE_FILL: &str = "Obraz";

use Input::{Check, Choice, Color, Integer, Number, Text};

/// The end styles of a segment (`SegmentStyle`), in the order of their codes.
const SEGMENT_ENDS: [&str; 12] = [
    "Domyślny",
    "Kreska",
    "Strzałka",
    "Widełki",
    "Pusty grot",
    "Pełny grot",
    "Puste koło",
    "Pełne koło",
    "Pusty kwadrat",
    "Pełny kwadrat",
    "Pusty romb",
    "Pełny romb",
];

// The order follows PropertiesPanelD. Slider, text and algebra controls
// are included in the five inspector tabs.
fields! {
    Name, Basic, "Nazwa", Text;
    Definition, Basic, "Definicja", Text;
    TextContent, Basic, "Tekst", Text;
    Caption, Basic, "Podpis", Text;
    DynamicCaption, Basic, "Tekst jako podpis", Text;
    Visible, Basic, "Pokaż obiekt", Check;
    ShowLabel, Basic, "Pokaż etykietę", Check;
    LabelMode, Basic, "Treść etykiety", Choice(&["Nazwa", "Nazwa i wartość", "Wartość", "Podpis", "Podpis i wartość"]);
    Trace, Basic, "Pokaż ślad", Check;
    Animating, Basic, "Animuj", Check;
    Fixed, Basic, "Unieruchom obiekt", Check;
    Auxiliary, Basic, "Obiekt pomocniczy", Check;
    CheckboxFixed, Basic, "Zablokuj położenie pola wyboru", Check;
    ImageBackground, Basic, "Obraz w tle", Check;
    AngleInterval, Basic, "Zakres kąta", Choice(&["0°–360°", "0°–180°", "180°–360°"]);
    RightAngle, Basic, "Wyróżnij kąt prosty", Check;
    OutlyingIntersections, Basic, "Zezwól na przecięcia poza obiektem", Check;
    TrimmedLines, Basic, "Pokaż przycięte proste przecięcia", Check;
    ListAsCombo, Basic, "Rysuj jako listę rozwijaną", Check;
    Color, Color, "Kolor obiektu", Color;
    FillOpacity, Color, "Krycie wypełnienia (%)", Integer(0, 100);
    TextBackground, Color, "Kolor tła tekstu", Color;
    SliderTrackColor, Color, "Kolor toru suwaka", Color;
    PointSize, Style, "Rozmiar punktu", Integer(1, 9);
    PointStyle, Style, "Kształt punktu", Choice(&["Kropka", "Krzyżyk", "Okrąg", "Plus", "Pełny romb", "Pusty romb", "Trójkąt w górę", "Trójkąt w dół", "Trójkąt w prawo", "Trójkąt w lewo", "Bez obramowania"]);
    Thickness, Style, "Grubość linii", Integer(0, 13);
    LineType, Style, "Styl linii", Choice(&["Ciągła", "Krótkie kreski", "Długie kreski", "Kropki", "Kreski i kropki"]);
    LineOpacity, Style, "Krycie linii (%)", Integer(0, 100);
    AngleRadius, Style, "Rozmiar łuku kąta (px)", Integer(10, 100);
    SlopeTriangleSize, Style, "Rozmiar trójkąta nachylenia", Integer(1, 10);
    DrawArrows, Style, "Rysuj strzałki", Check;
    ShowOnAxis, Style, "Pokaż na osi x", Check;
    FillType, Style, "Wypełnienie", Choice(&["Standardowe", "Kreskowanie", "Podwójne kreskowanie", "Szachownica", "Kropki", "Plaster miodu", "Cegła", "Splot", "Symbole", IMAGE_FILL]);
    FillInverse, Style, "Odwrócone wypełnienie", Check;
    HatchAngle, Style, "Kąt kreskowania (°)", Integer(0, 180);
    HatchDistance, Style, "Odstęp kreskowania (px)", Integer(5, 50);
    FillSymbol, Style, "Symbol wypełnienia", Text;
    ImageInterpolate, Style, "Wygładzaj obraz", Check;
    InputLength, Style, "Szerokość pola tekstowego (znaki)", Integer(1, 100);
    TextAlign, Style, "Wyrównanie", Choice(&["Do lewej", "Do środka", "Do prawej"]);
    ButtonFixedSize, Style, "Stały rozmiar przycisku", Check;
    ButtonWidth, Style, "Szerokość przycisku (px)", Integer(24, 500);
    ButtonHeight, Style, "Wysokość przycisku (px)", Integer(24, 500);
    AngleDecoration, Style, "Znaczniki kąta", Choice(&["Brak", "Dwa łuki", "Trzy łuki", "Jedna kreska", "Dwie kreski", "Trzy kreski", "Strzałka przeciwnie do wskazówek zegara", "Strzałka zgodnie ze wskazówkami zegara"]);
    SegmentStart, Style, "Początek odcinka", Choice(&SEGMENT_ENDS);
    SegmentEnd, Style, "Koniec odcinka", Choice(&SEGMENT_ENDS);
    // `VectorHeadStyleModel` ("Styl" in the Style tab, named after the vector
    // here as the tab has the name): `VectorHeadStyle.DEFAULT`, `ARROW`
    VectorArrow, Style, "Styl wektora", Choice(&["Domyślny", "Strzałka"]);
    SegmentDecoration, Style, "Znaczniki odcinka", Choice(&["Brak", "Jedna kreska", "Dwie kreski", "Trzy kreski", "Jedna strzałka", "Dwie strzałki", "Trzy strzałki"]);
    TextSize, Style, "Rozmiar tekstu (%)", Number(1.0, 10000.0);
    TextBold, Style, "Pogrubienie", Check;
    TextItalic, Style, "Kursywa", Check;
    TextSerif, Style, "Czcionka szeryfowa", Check;
    TextLatex, Style, "Formuła LaTeX", Check;
    SliderKnob, Style, "Rozmiar uchwytu suwaka (px)", Number(1.0, 63.5);
    Absolute, Position, "Położenie względem ekranu", Check;
    Anchor, Position, "Punkt zaczepienia", Text;
    PositionX, Position, "Położenie X", Number(-1e9, 1e9);
    PositionY, Position, "Położenie Y", Number(-1e9, 1e9);
    StartPoint, Position, "Punkt początkowy", Text;
    ImageCorner1, Position, "Róg 1", Text;
    ImageCorner2, Position, "Róg 2", Text;
    ImageCorner4, Position, "Róg 4", Text;
    ImageCenter, Position, "Środek", Text;
    CenterImage, Position, "Wyśrodkuj obraz", Check;
    LabelX, Position, "Przesunięcie etykiety X (px)", Integer(-32768, 32767);
    LabelY, Position, "Przesunięcie etykiety Y (px)", Integer(-32768, 32767);
    Condition, Advanced, "Warunek wyświetlania", Text;
    DynamicSpace, Advanced, "Przestrzeń kolorów", Choice(&["RGB", "HSV", "HSL"]);
    DynamicRed, Advanced, "Składowa koloru 1", Text;
    DynamicGreen, Advanced, "Składowa koloru 2", Text;
    DynamicBlue, Advanced, "Składowa koloru 3", Text;
    DynamicAlpha, Advanced, "Dynamiczne krycie wypełnienia", Text;
    Layer, Advanced, "Warstwa", Integer(0, 9);
    Tooltip, Advanced, "Podpowiedź", Choice(&["Automatycznie", "Włączona", "Wyłączona", "Podpis", "Następna komórka"]);
    Selectable, Advanced, "Zezwalaj na wybieranie", Check;
    LineEquation, Advanced, "Postać równania prostej", Choice(&["Ogólna", "Kierunkowa", "Parametryczna", "Postać ax + by + c = 0", "Postać wejściowa"]);
    ConicEquation, Advanced, "Postać równania krzywej stożkowej", Choice(&["Ogólna", "Kanoniczna", "Parametryczna"]);
    SimplifyCoefficients, Advanced, "Upraszczaj współczynniki", Check;
    Symbolic, Advanced, "Tryb symboliczny", Check;
    CoordStyle, Position, "Współrzędne", Choice(&["Współrzędne kartezjańskie", "Współrzędne biegunowe", "Liczba zespolona"]);
    SliderMin, Advanced, "Minimum suwaka", Text;
    SliderMax, Advanced, "Maksimum suwaka", Text;
    SliderWidth, Advanced, "Długość suwaka", Number(0.1, 10000.0);
    SliderHorizontal, Advanced, "Suwak poziomy", Check;
    SliderFixed, Advanced, "Zablokuj położenie suwaka", Check;
    SliderRandom, Advanced, "Losowe wartości suwaka", Check;
    SliderStep, Advanced, "Krok suwaka", Number(0.0, 1e9);
    AnimationStep, Advanced, "Przyrost", Text;
    VerticalIncrement, Advanced, "Przyrost pionowy", Text;
    AnimationSpeed, Advanced, "Prędkość animacji", Number(-100.0, 100.0);
    DecimalPlaces, Advanced, "Miejsca po przecinku", Integer(0, 15);
    SignificantFigures, Advanced, "Cyfry znaczące", Integer(1, 15);
    AnimationMode, Advanced, "Tryb animacji", Choice(&["W obie strony", "Rosnąco", "Malejąco", "Rosnąco raz"]);
    InFirstView, Advanced, "Położenie: Grafika", Check;
    InSecondView, Advanced, "Położenie: Grafika 2", Check;
}

/// The element tags without a live field of `id`: an edit of the window,
/// else what the file saved for the object (`saved`) or a snapshot kept.
pub fn file_tags<'a>(
    c: &'a Construction,
    saved: Option<&'a geo_import::export::ObjectStyle>,
    id: Id,
) -> geo_import::FileTags<'a> {
    let class = geo_import::export::element_class(c.kind(id));
    geo_import::FileTags::new(class, saved, c.appearance(id))
}

/// The attribute `key` of the element tag `name` without a live field.
pub fn file_tag<'a>(
    c: &'a Construction,
    saved: Option<&'a geo_import::export::ObjectStyle>,
    id: Id,
    name: &str,
    key: &str,
) -> Option<&'a str> {
    file_tags(c, saved, id).attr(name, key)
}

/// Whether the properties show the slider tab of `id`: a free number or a
/// free angle installed as a slider (`SliderModel.isValidAt`: an
/// independent `GeoNumeric`, which a `GeoAngle` is).
pub fn is_slider(c: &Construction, id: Id) -> bool {
    c.slider_default_slot(id).is_some()
        && matches!(
            (c.kind(id), c.def(id)),
            (Kind::Number, Def::Number(_)) | (Kind::Angle, Def::Angle(_))
        )
}

/// Whether `id` is an angle slider, whose interval and increment the
/// slider tab shows in degrees (`SliderModel`, `AnimationStepModel`:
/// `formatAngle`).
pub fn is_angle_slider(c: &Construction, id: Id) -> bool {
    c.kind(id) == Kind::Angle && is_slider(c, id)
}

impl Field {
    /// The views the object belongs to (`ViewLocationModel`).
    pub fn is_location(self) -> bool {
        matches!(self, Self::InFirstView | Self::InSecondView)
    }

    pub fn input_for(self, c: &Construction, id: Id) -> Input {
        if self == Self::Thickness && c.has_slider_bounds(id) {
            return Number(-f64::MAX, 127.5);
        }
        // the increment of an angle is typed with its unit, `5°`
        if self == Self::SliderStep && is_angle_slider(c, id) {
            return Text;
        }
        self.input()
    }

    pub fn label_for(self, c: &Construction, id: Id) -> &'static str {
        if self == Self::Thickness && c.has_slider_bounds(id) {
            return "Grubość linii (px)";
        }
        if self == Self::TextBackground && c.kind(id) != Kind::Text {
            return "Kolor tła";
        }
        self.label()
    }

    pub fn supports(self, c: &Construction, id: Id) -> bool {
        self.supports_with(c, None, id)
    }

    /// Whether the dialog offers the field to `id`; `saved` is the
    /// presentation its file saved, which decides what a fill shows.
    pub fn supports_with(
        self,
        c: &Construction,
        saved: Option<&geo_import::export::ObjectStyle>,
        id: Id,
    ) -> bool {
        if !c.exists(id) {
            return false;
        }
        use Field::*;
        use Kind as K;
        let kind = c.kind(id);
        let slider = is_slider(c, id);
        let checkbox = kind == K::Boolean && matches!(c.def(id), Def::Boolean(_));
        let text = kind == K::Text;
        let control = matches!(kind, K::InputBox | K::Button);
        let angle = kind == K::Angle && c.angle_style(id).is_some_and(|s| s.xml_code() < 3);
        let image = kind == K::Image && c.image(id).is_some();
        // where a raw image is: on the screen, or by its corners or centre
        let placement = c.image(id).map(|image| image.placement);
        let on_screen = matches!(placement, Some(ImagePlacement::Screen(_)));
        let centered = matches!(
            placement,
            Some(ImagePlacement::World { centered: true, .. })
        );
        let unanchored_text = text
            && c.text_position(id).is_some_and(|position| {
                use geo_kernel::kernel::text::TextPosition;
                matches!(
                    position,
                    TextPosition::Origin | TextPosition::World { .. } | TextPosition::Screen { .. }
                )
            });
        let line = matches!(
            kind,
            K::Segment | K::Line | K::Ray | K::PolyLine | K::Vector
        );
        let fill = matches!(kind, K::Angle | K::Polygon);
        // `isFillable`, and the pattern in effect.
        let fillable = crate::fill::is_fillable(c, id);
        let pattern = crate::fill::fill(c, saved, id)
            .map_or(crate::hatching::Pattern::Standard, |fill| fill.pattern);
        let drawable = slider || checkbox || !matches!(kind, K::Number | K::Boolean);
        // a turtle is a point without a point's drawing
        let turtle = c.turtle(id).is_some();
        let label =
            drawable && !turtle && !matches!(kind, K::Image | K::Text | K::Locus | K::PenStroke);
        // `GeoList.showLineProperties` and `showPointProperties`: a list
        // shows them for the unnamed members that do.
        let list_member = |of: &dyn Fn(Kind) -> bool| {
            kind == K::List
                && c.elements(id).is_some_and(|list| {
                    (0..list.len()).any(|k| {
                        matches!(list.get(k), Some(geo_kernel::expr::Element::Value(member, _)) if of(member))
                            && list.object(k).is_none_or(|o| crate::scriptlog::is_internal(c, o))
                    })
                })
        };
        let path = |kind: Kind| {
            matches!(
                kind,
                K::Segment
                    | K::Line
                    | K::Ray
                    | K::PolyLine
                    | K::Vector
                    | K::Polygon
                    | K::Circle
                    | K::Conic
                    | K::Arc
                    | K::Sector
                    | K::Curve
                    | K::Function
                    | K::ImplicitCurve
                    | K::Locus
                    | K::PenStroke
            )
        };
        let list_lines = list_member(&path);
        let angle_list = kind == K::List
            && c.elements(id).is_some_and(|list| {
                !list.is_empty()
                    && (0..list.len()).all(|k| {
                        matches!(
                            list.get(k),
                            Some(geo_kernel::expr::Element::Value(K::Angle, _))
                        )
                    })
            });
        // `isInherentlyMoveable`: a free point or vector, a point on a path
        let moves_by_itself = !turtle
            && match kind {
                K::Point => c.def(id).is_free() || c.is_point_on_path(id),
                K::Vector => c.def(id).is_free(),
                _ => false,
            };
        match self {
            // `ObjectNameModel`: one object at a time (`Workbench::offers`);
            // the definition of every object but a free text
            Name => true,
            Definition => !c.is_independent_text(id),
            // `TextEditPanel` for a free text; the field has one line, so a
            // text with a line break keeps its own editor
            TextContent => {
                c.is_independent_text(id) && !c.text(id).unwrap_or_default().contains('\n')
            }
            // `ObjectNameModel`: every object but a text
            Caption => label || (drawable && matches!(kind, K::Image | K::Locus | K::PenStroke)),
            Visible | Condition | Selectable | Layer | Tooltip | InFirstView | InSecondView => {
                drawable
            }
            // `isLabelShowable`: a locus shows its label
            ShowLabel => label || (drawable && matches!(kind, K::Locus | K::PenStroke)),
            // `AnimationStepProperty` and `VerticalStepProperty`: an object
            // that moves by itself (`needsAnimationAttributes`) and is no
            // slider, which has a step of its own
            AnimationStep => moves_by_itself && kind != K::Number && kind != K::Angle,
            VerticalIncrement => moves_by_itself && kind == K::Point,
            // `DynamicCaptionPanelD`: any object takes a text as its caption
            DynamicCaption => drawable,
            // `ShowLabelModel` offers the mode combo with the check box
            LabelMode => label || (drawable && matches!(kind, K::Locus | K::PenStroke)),
            // the offset of an image, and of a text at a start point, which
            // `GeoText` writes there only
            LabelX | LabelY => {
                label
                    || image
                    || text
                        && c.text_position(id).is_some_and(|position| {
                            use geo_kernel::kernel::text::TextPosition;
                            matches!(
                                position,
                                TextPosition::Point(_) | TextPosition::ScreenPoint(_)
                            )
                        })
            }
            // `isFixable`: a dependent boolean is not; a visible checkbox,
            // slider or number drawing neither (`Workbench::offers_to`)
            Fixed => kind != K::Boolean || c.reads(id).is_empty(),
            // `Traceable`
            Trace => drawable && !turtle && (matches!(kind, K::Point | K::List) || path(kind)),
            Auxiliary => true,
            Color | DynamicSpace | DynamicRed | DynamicGreen | DynamicBlue => drawable && !image,
            DynamicAlpha => fill,
            FillOpacity => fillable || image,
            // The filling panel of the style tab (`FillingPanelD`): the
            // type for every fillable object, the angle slider for the
            // patterns whose tile follows it, the distance for every
            // pattern, the symbol for symbols only, and inverse filling
            // where `isInverseFillable` allows it.
            FillType => fillable,
            FillInverse => fillable && crate::fill::is_inverse_fillable(c, id),
            HatchAngle => fillable && pattern.has_angle(),
            HatchDistance => fillable && pattern.is_hatch(),
            FillSymbol => fillable && pattern == crate::hatching::Pattern::Symbols,
            // `hasBackgroundColor`: a text, a button, an input box, and a
            // list drawn as a drop-down list
            TextBackground => {
                text || control
                    || (kind == K::List
                        && file_tag(c, saved, id, "comboBox", "val") == Some("true"))
            }
            TextLatex | Anchor => text,
            // `TextOptionsModel`: a button, an input box and a list have a
            // text style; an input box leaves out bold and italic and
            // switches the font of its content
            TextSize | TextSerif => text || control || kind == K::List,
            TextBold | TextItalic => text || kind == K::Button || kind == K::List,
            CheckboxFixed => checkbox,
            ImageBackground | ImageInterpolate => image,
            AngleInterval => angle && !c.def(id).is_free(),
            // `RightAngleModel`: a list of angles too (`isAngleList`)
            RightAngle => angle || angle_list,
            AngleRadius => angle,
            // `CoordsModel`: not for a fixed object
            CoordStyle => c.takes_coordinate_style(id) && !c.appearance(id).fixed.unwrap_or(false),
            // The dialog offers it to every LimitedPath (OutlyingIntersectionsModel).
            OutlyingIntersections => kind.is_limited_path(),
            PointSize | PointStyle => kind == K::Point || list_member(&|kind| kind == K::Point),
            // `showLineProperties`: a pie chart, an inequality of two
            // variables, and a list for its members
            Thickness => {
                line || fill
                    || slider
                    || list_lines
                    || matches!(
                        kind,
                        K::Circle
                            | K::Conic
                            | K::Arc
                            | K::Sector
                            | K::Curve
                            | K::Function
                            | K::ImplicitCurve
                            | K::Locus
                            | K::PenStroke
                            | K::PieChart
                            | K::FunctionNVar
                    )
            }
            // every path (`GeoElement.showLineProperties`), and a list
            // for its unnamed members
            LineType => {
                line || list_lines
                    || matches!(kind, K::PieChart | K::FunctionNVar)
                    || matches!(
                        kind,
                        K::Polygon
                            | K::Circle
                            | K::Conic
                            | K::Arc
                            | K::Sector
                            | K::Curve
                            | K::Function
                            | K::ImplicitCurve
                            | K::Locus
                            | K::PenStroke
                    )
            }
            // `hasLineOpacity`: not for an inequality
            LineOpacity => {
                line || fill
                    || slider
                    || list_lines
                    || kind == K::PieChart
                    || matches!(
                        kind,
                        K::Circle
                            | K::Conic
                            | K::Arc
                            | K::Sector
                            | K::Curve
                            | K::Function
                            | K::ImplicitCurve
                            | K::Locus
                            | K::PenStroke
                    )
            }
            InputLength => kind == K::InputBox,
            // `TextFieldAlignmentModel`
            TextAlign => kind == K::InputBox,
            // `ButtonSizeModel`: a button that is not an input box; the
            // size fields once the size is fixed (`Workbench::offers_to`)
            ButtonFixedSize | ButtonWidth | ButtonHeight => kind == K::Button,
            // `TrimmedIntersectionLinesModel`
            TrimmedLines => kind == K::Point && c.is_intersection(id),
            // `ListAsComboModel`
            ListAsCombo => kind == K::List,
            // `SlopeTriangleSizeModel`
            SlopeTriangleSize => {
                kind == K::Number
                    && matches!(
                        c.def(id),
                        Def::Measure(geo_kernel::algo::measure::MeasureDef::Slope(_))
                    )
            }
            // `GeoLocus.hasDrawArrows`: a slope field
            DrawArrows => {
                kind == K::Locus
                    && matches!(
                        c.def(id),
                        Def::Locus(geo_kernel::kernel::locus::LocusDef::SlopeField(_))
                    )
            }
            // `IneqStyleModel`: an inequality in one variable but y
            ShowOnAxis => c.is_line_inequality(id),
            // `SimplifyCoefficientsModel`: a defined function
            SimplifyCoefficients => kind == K::Function && c.value(id).is_defined(),
            // `SymbolicModel`: a number (an angle too), a text, an input box
            Symbolic => matches!(kind, K::Number | K::Angle | K::Text | K::InputBox),
            // `DecoAngleModel` and `DecoSegmentModel`: an angle for the
            // angle marks; a segment, or a list that hands them to its
            // segments (`GeoList` is a `SegmentProperties`).
            AngleDecoration => angle,
            // and `TextOptionsModel.hasRounding`: a dependent text
            DecimalPlaces | SignificantFigures => {
                matches!(c.def(id), Def::InputBox(Some(link)) if c.kind(link).is_number())
                    || (text && !c.is_independent_text(id))
            }
            SegmentStart | SegmentEnd => kind == K::Segment,
            SegmentDecoration => matches!(kind, K::Segment | K::List),
            VectorArrow => kind == K::Vector,
            // `AbsoluteScreenLocationModel`: not a centred image
            Absolute => unanchored_text || slider || (image && !centered),
            PositionX | PositionY => {
                slider
                    || checkbox
                    || unanchored_text
                    || matches!(kind, K::InputBox | K::Button)
                    || on_screen
            }
            // `ImageCornerModel`: the corners of an image placed in the
            // world, or its centre; `CenterImageModel`: such an image
            ImageCorner1 | ImageCorner2 | ImageCorner4 => image && !on_screen && !centered,
            ImageCenter => centered,
            // `StartPointModel`: a locateable object that is not an image,
            // not `Vector(A, B)` and not placed on the screen; a text has
            // its own anchor field
            StartPoint => {
                kind == K::List
                    || (kind == K::Vector
                        && !matches!(
                            c.def(id),
                            Def::Vector(geo_kernel::algo::vector::VectorDef::Between(..))
                        ))
            }
            CenterImage => image && !on_screen,
            // `LineEqnModel.isValid`: a GeoLine, a ray too
            LineEquation => matches!(kind, K::Line | K::Ray),
            ConicEquation => matches!(kind, K::Circle | K::Conic | K::Arc | K::Sector),
            Animating | SliderTrackColor | SliderKnob | SliderMin | SliderMax | SliderWidth
            | SliderHorizontal | SliderFixed | SliderRandom | SliderStep | AnimationSpeed
            | AnimationMode => {
                // the animation fields belong to every object that can animate
                // (a point on a path too), the slider ones to a slider
                slider
                    || (matches!(self, Animating | AnimationSpeed | AnimationMode)
                        && c.is_animatable(id)
                        // a turtle has neither a speed nor a mode
                        && (self == Animating || c.turtle(id).is_none()))
            }
        }
    }
}
