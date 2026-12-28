// Property eligibility, order, and ranges follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/PropertiesPanelD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/properties/SliderPropertiesPanelD.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/LineStyleModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/LayerModel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/ReflexAngleModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/RightAngleModel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Inspector tabs and the selection captured when the inspector opens.

use crate::workbench::Workbench;
use geo_kernel::kernel::image::ImagePlacement;
use geo_kernel::{Construction, Def, Id, Kind};

mod conic;
pub use conic::{ConicForms, CONIC_EQUATIONS};

pub(crate) const DECIMAL_PLACES: [u32; 9] = [0, 1, 2, 3, 4, 5, 10, 13, 15];
pub(crate) const SIGNIFICANT_FIGURES: [u32; 4] = [3, 5, 10, 15];
const ROUNDING_CHOICES: [&str; 14] = [
    "Domyślne",
    "0 miejsc po przecinku",
    "1 miejsce po przecinku",
    "2 miejsca po przecinku",
    "3 miejsca po przecinku",
    "4 miejsca po przecinku",
    "5 miejsc po przecinku",
    "10 miejsc po przecinku",
    "13 miejsc po przecinku",
    "15 miejsc po przecinku",
    "3 cyfry znaczące",
    "5 cyfr znaczących",
    "10 cyfr znaczących",
    "15 cyfr znaczących",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Basic,
    Text,
    Slider,
    Color,
    Style,
    Position,
    Algebra,
    Advanced,
    Scripting,
}

impl Tab {
    pub const ALL: [Self; 9] = [
        Self::Basic,
        Self::Text,
        Self::Slider,
        Self::Color,
        Self::Style,
        Self::Position,
        Self::Algebra,
        Self::Advanced,
        Self::Scripting,
    ];
}

pub const MAX_EDIT_TARGETS: usize = 512;

pub struct Dialog {
    pub tab: Tab,
    pub draft: Option<(Field, String)>,
    pub fill_image_path: Option<String>,
    pub fields: Vec<Field>,
    pub error: Option<EditError>,
    /// The bar or slice chosen in the Color and in the Style tab, from 1; 0
    /// is all of them.
    chart_parts: [usize; 2],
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
                .filter(|field| !matches!(field, Field::DecimalPlaces | Field::SignificantFigures))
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
            fill_image_path: None,
            fields,
            error,
            chart_parts: [0; 2],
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
            let part = self.chart_part(c, Tab::Style).map_or(0, |(part, _)| part);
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
                            let saved = saved.get(label.as_str()).map(AsRef::as_ref);
                            field.supports_part(c, saved, id, part)
                        })
                    })
                })
                .collect();
        }
    }

    pub fn targets(&self) -> &[String] {
        &self.targets
    }

    /// The bar or slice chosen in `tab`, from 1, or 0 for all of them, and how
    /// many each chart of the window has. `None` where there is no such choice.
    pub fn chart_part(&self, c: &Construction, tab: Tab) -> Option<(usize, usize)> {
        let part = self.chart_parts[chart_part_tab(tab)?];
        let count = self.targets.iter().try_fold(usize::MAX, |least, label| {
            let id = c.id(label).filter(|&id| c.has_chart_parts(id))?;
            Some(least.min(c.chart(id).map_or(0, |chart| chart.parts())))
        })?;
        Some((if part > count { 0 } else { part }, count))
    }

    /// Chooses a bar or slice for the open tab.
    pub fn choose_chart_part(&mut self, part: usize) {
        if let Some(tab) = chart_part_tab(self.tab) {
            self.chart_parts[tab] = part;
        }
    }

    /// The name field gave the one object of the window the name `label`.
    pub fn retarget(&mut self, label: &str) {
        if let [target] = self.targets.as_mut_slice() {
            label.clone_into(target);
        }
    }
}

/// Where `Dialog::chart_parts` has the choice of `tab`.
fn chart_part_tab(tab: Tab) -> Option<usize> {
    match tab {
        Tab::Color => Some(0),
        Tab::Style => Some(1),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub enum Input {
    Check,
    Choice(&'static [&'static str]),
    Integer(i32, i32),
    Number(f64, f64),
    Text,
    Multiline,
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

/// The fill with a picture. Choosing it opens the file picker.
pub const IMAGE_FILL: &str = "Obraz";

use Input::{Check, Choice, Color, Integer, Multiline, Number, Text};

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

// Property tabs follow PropertiesPanelD and SliderPropertiesPanelD.
fields! {
    Name, Basic, "Nazwa", Text;
    Definition, Basic, "Definicja", Text;
    TextContent, Text, "Treść tekstu", Multiline;
    Caption, Basic, "Podpis", Text;
    UseDynamicCaption, Basic, "Użyj tekstu jako podpisu", Check;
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
    SliderTrackColor, Slider, "Kolor toru suwaka", Color;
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
    TextSize, Text, "Rozmiar tekstu (%)", Number(1.0, 10000.0);
    TextBold, Text, "Pogrubienie", Check;
    TextItalic, Text, "Kursywa", Check;
    TextSerif, Text, "Czcionka szeryfowa", Check;
    TextLatex, Text, "Formuła LaTeX", Check;
    SliderKnob, Slider, "Rozmiar uchwytu suwaka (px)", Number(0.0, f64::MAX);
    Absolute, Position, "Położenie względem ekranu", Check;
    Anchor, Position, "Punkt zaczepienia", Text;
    PositionX, Position, "Położenie X", Number(f64::MIN, f64::MAX);
    PositionY, Position, "Położenie Y", Number(f64::MIN, f64::MAX);
    StartPoint, Position, "Punkt początkowy", Text;
    ImageCorner1, Position, "Róg 1", Text;
    ImageCorner2, Position, "Róg 2", Text;
    ImageCorner4, Position, "Róg 4", Text;
    ImageCenter, Position, "Środek", Text;
    CenterImage, Position, "Wyśrodkuj obraz", Check;
    LabelX, Position, "Przesunięcie etykiety X (px)", Integer(i32::MIN, i32::MAX);
    LabelY, Position, "Przesunięcie etykiety Y (px)", Integer(i32::MIN, i32::MAX);
    Condition, Advanced, "Warunek wyświetlania", Text;
    DynamicSpace, Advanced, "Przestrzeń kolorów", Choice(&["RGB", "HSV", "HSL"]);
    DynamicRed, Advanced, "Składowa koloru 1", Text;
    DynamicGreen, Advanced, "Składowa koloru 2", Text;
    DynamicBlue, Advanced, "Składowa koloru 3", Text;
    DynamicAlpha, Advanced, "Dynamiczne krycie wypełnienia", Text;
    Layer, Advanced, "Warstwa", Integer(0, 9);
    Tooltip, Advanced, "Podpowiedź", Choice(&["Automatycznie", "Włączona", "Wyłączona", "Podpis", "Następna komórka"]);
    Selectable, Advanced, "Zezwalaj na wybieranie", Check;
    LineEquation, Algebra, "Postać równania prostej", Choice(&["Ogólna", "Kierunkowa", "Parametryczna", "Postać ax + by + c = 0", "Postać wejściowa"]);
    ConicEquation, Algebra, "Postać równania krzywej stożkowej", Choice(&["Ogólna", "Kanoniczna", "Parametryczna"]);
    SimplifyCoefficients, Algebra, "Upraszczaj współczynniki", Check;
    Symbolic, Algebra, "Tryb symboliczny", Check;
    CoordStyle, Algebra, "Współrzędne", Choice(&["Współrzędne kartezjańskie", "Współrzędne biegunowe", "Liczba zespolona"]);
    SliderMin, Slider, "Minimum suwaka", Text;
    SliderMax, Slider, "Maksimum suwaka", Text;
    SliderWidth, Slider, "Długość suwaka", Number(f64::MIN, f64::MAX);
    SliderHorizontal, Slider, "Suwak poziomy", Check;
    SliderFixed, Slider, "Zablokuj położenie suwaka", Check;
    SliderRandom, Slider, "Losowe wartości suwaka", Check;
    SliderStep, Slider, "Krok suwaka", Number(0.0, f64::MAX);
    AnimationStep, Algebra, "Przyrost", Text;
    VerticalIncrement, Algebra, "Przyrost pionowy", Text;
    // The reference's speed field takes any finite number; the kernel
    // clamps the speed it animates with (`MAX_ANIMATION_SPEED`).
    AnimationSpeed, Algebra, "Prędkość animacji", Number(f64::MIN, f64::MAX);
    Rounding, Text, "Zaokrąglenie", Choice(&ROUNDING_CHOICES);
    DecimalPlaces, Text, "Miejsca po przecinku", Integer(0, 15);
    SignificantFigures, Text, "Cyfry znaczące", Integer(1, 15);
    AnimationMode, Algebra, "Tryb animacji", Choice(&["W obie strony", "Rosnąco", "Malejąco", "Rosnąco raz"]);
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

/// Whether one element of a list has a background colour, which the copy a
/// list makes as its template element keeps (`GeoList.hasBackgroundColor`):
/// a text, a button or an input box, or a list whose first element has one.
fn has_background(element: geo_kernel::expr::Element) -> bool {
    use geo_kernel::expr::Element;
    match element {
        Element::Text(_) => true,
        Element::List(list) => list.get(0).is_some_and(has_background),
        Element::Value(kind, _) => matches!(kind, Kind::Text | Kind::Button | Kind::InputBox),
    }
}

/// Whether the properties show the slider tab of `id`: a free number or a
/// free angle installed as a slider (`SliderModel.isValidAt`: an
/// independent `GeoNumeric`, which a `GeoAngle` is).
pub fn is_slider(c: &Construction, id: Id) -> bool {
    c.slider_default_slot(id).is_some() && c.is_free_scalar(id)
}

/// Whether `id` is an angle slider, whose interval and increment the
/// slider tab shows in degrees (`SliderModel`, `AnimationStepModel`:
/// `formatAngle`).
pub fn is_angle_slider(c: &Construction, id: Id) -> bool {
    c.kind(id) == Kind::Angle && is_slider(c, id)
}

// SymbolicModel asks GeoList.getGeoElementForPropertiesDialog for the
// first member of each nonempty, homogeneous list. Cache that decision by
// the list's value revision so the dialog need not scan it every frame.
fn symbolic_list(c: &Construction, id: Id) -> bool {
    use geo_kernel::expr::{Element, List};
    use std::cell::Cell;

    fn offered(mut list: List<'_>) -> bool {
        let kind = |item: Element<'_>| match item {
            Element::Value(kind, _) => kind,
            Element::Text(_) => Kind::Text,
            Element::List(_) => Kind::List,
        };
        loop {
            let Some(first) = list.get(0) else {
                return false;
            };
            let representative = kind(first);
            if !list.iter().all(|item| kind(item) == representative) {
                return false;
            }
            match first {
                Element::List(nested) => list = nested,
                _ => {
                    return matches!(
                        representative,
                        Kind::Number | Kind::Angle | Kind::Text | Kind::InputBox
                    )
                }
            }
        }
    }

    const SLOTS: usize = 64;
    type OfferSlot = Cell<Option<([u64; 2], bool)>>;
    thread_local! {
        static CACHE: [OfferSlot; SLOTS] =
            const { [const { Cell::new(None) }; SLOTS] };
    }
    let Some(list) = c.elements(id) else {
        return false;
    };
    let Some(revision) = c.list_value_revision(id) else {
        return offered(list);
    };
    CACHE.with(|cache| {
        let slot = &cache[revision[1] as usize % SLOTS];
        if let Some((key, result)) = slot.get() {
            if key == revision {
                return result;
            }
        }
        let result = offered(list);
        slot.set(Some((revision, result)));
        result
    })
}

// GeoList.updateDrawableFlag checks every member, including those past
// the canvas work limit. Cache the classification, never the list itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AngleList {
    Other,
    Drawn,
    Undrawn,
    CheckSliders,
}

fn angle_list(c: &Construction, id: Id) -> AngleList {
    use geo_kernel::expr::Element;
    use std::cell::Cell;
    use AngleList::*;

    let Some(list) = c.elements(id).filter(|list| !list.is_empty()) else {
        return Other;
    };
    let classify = || {
        let mut result = Drawn;
        for (k, item) in list.iter().enumerate() {
            if !matches!(item, Element::Value(Kind::Angle, _)) {
                return Other;
            }
            if result == Undrawn {
                continue;
            }
            match list.object(k) {
                Some(angle) if c.def(angle).is_free() => result = CheckSliders,
                Some(angle) if c.angle_geometry(angle).is_none() => result = Undrawn,
                None if !list.has_angle_geometry(k) => result = Undrawn,
                _ => {}
            }
        }
        result
    };
    let Some(revision) = c.list_value_revision(id) else {
        return classify();
    };
    const SLOTS: usize = 64;
    type Entry = Cell<Option<([u64; 2], AngleList)>>;
    thread_local! {
        static CACHE: [Entry; SLOTS] = const { [const { Cell::new(None) }; SLOTS] };
    }
    CACHE.with(|cache| {
        let slot = &cache[revision[1] as usize % SLOTS];
        if let Some((key, result)) = slot.get() {
            if key == revision {
                return result;
            }
        }
        let result = classify();
        slot.set(Some((revision, result)));
        result
    })
}

fn unbounded_angle_list(c: &Construction, id: Id) -> bool {
    match angle_list(c, id) {
        AngleList::Undrawn => true,
        // Installing a slider need not change the list value.
        AngleList::CheckSliders => c.elements(id).is_some_and(|list| {
            (0..list.len()).any(|k| list.object(k).is_some_and(|a| is_angle_slider(c, a)))
        }),
        _ => false,
    }
}

impl Field {
    /// The views the object belongs to (`ViewLocationModel`).
    pub fn is_location(self) -> bool {
        matches!(self, Self::InFirstView | Self::InSecondView)
    }

    /// What a single bar or slice of a chart can have of its own.
    pub fn is_of_chart_parts(self) -> bool {
        use Field::*;
        matches!(
            self,
            Color | FillOpacity | FillType | HatchAngle | HatchDistance | FillSymbol
        )
    }

    /// As `supports_with`, with the bar or slice `part` chosen in the Style
    /// tab: the fields of a pattern are there for the one this part has.
    fn supports_part(
        self,
        c: &Construction,
        saved: Option<&geo_import::export::ObjectStyle>,
        id: Id,
        part: usize,
    ) -> bool {
        use crate::hatching::Pattern;
        let pattern = || {
            let parts = crate::chart_parts::Parts::of(c, saved, id);
            let code = parts.get(part).and_then(|part| part.style.fill);
            code.and_then(Pattern::from_code)
                .unwrap_or(Pattern::Standard)
        };
        match self {
            Self::HatchAngle if part > 0 => pattern().has_angle(),
            Self::HatchDistance if part > 0 => pattern().is_hatch(),
            Self::FillSymbol if part > 0 => pattern() == Pattern::Symbols,
            _ => self.supports_with(c, saved, id),
        }
    }

    pub fn tab_for(self, c: &Construction, id: Id) -> Tab {
        if is_slider(c, id)
            && matches!(
                self,
                Self::Color
                    | Self::Thickness
                    | Self::LineOpacity
                    | Self::AnimationSpeed
                    | Self::AnimationMode
            )
        {
            return Tab::Slider;
        }
        self.tab()
    }

    pub fn input_for(self, c: &Construction, id: Id) -> Input {
        if self == Self::ConicEquation {
            return Choice(&CONIC_EQUATIONS);
        }
        // ReflexAngleModel permits unbounded angles on a list that is
        // not drawable. GeoList checks every member, except that a list
        // drawn as a combo box is always drawable.
        if self == Self::AngleInterval
            && c.kind(id) == Kind::List
            && !crate::widget::is_drop_down(c, id)
            && unbounded_angle_list(c, id)
        {
            return Choice(&["0°–360°", "0°–180°", "180°–360°", "−∞ – +∞"]);
        }
        if self == Self::Thickness && c.has_slider_bounds(id) {
            return Number(-f64::MAX, f64::from(i32::MAX) / 2.0);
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
        if kind == K::List && matches!(self, AngleInterval | RightAngle) {
            return angle_list(c, id) != AngleList::Other;
        }
        if self == Symbolic && kind == K::List {
            return symbolic_list(c, id);
        }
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
        // an area, a chart or the triangle of a slope
        let chart = c.is_drawn_number(id) && !c.number_off_drawing(id);
        let drawable = slider || checkbox || chart || !matches!(kind, K::Number | K::Boolean);
        // `GeoNumeric.isDrawable`: also a number typed as such, which shows
        // nothing; every Boolean value is
        let listed = drawable || kind == K::Boolean || matches!(c.def(id), Def::Number(_));
        // a turtle is a point without a point's drawing
        let turtle = c.turtle(id).is_some();
        let label =
            drawable && !turtle && !matches!(kind, K::Image | K::Text | K::Locus | K::PenStroke);
        // `isLabelShowable`: a locus shows its label too, a Boolean value or
        // a plain number only while it depends on nothing
        let labelled = label
            || matches!(kind, K::Locus | K::PenStroke)
            || (listed && matches!(kind, K::Number | K::Boolean) && c.reads(id).is_empty());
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
                    | K::Angle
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
            // `TextEditPanel` for an independent text.
            TextContent => c.is_independent_text(id),
            // `ObjectNameModel`: every object but a text
            Caption => !text && !turtle,
            // `SelectionAllowedModel`: every object
            Selectable => true,
            // `ShowObjectModel`: not for a locked number, as a box plot is
            // from the start
            Visible => {
                let box_plot = matches!(c.def(id), Def::Chart(chart) if chart.is_box_plot());
                drawable && !(chart && c.appearance(id).fixed.unwrap_or(box_plot))
            }
            Condition | InFirstView | InSecondView => drawable,
            // `LayerModel`, `TooltipModel`
            Layer | Tooltip => listed,
            ShowLabel => labelled,
            // `AnimationStepProperty` and `VerticalStepProperty`: an object
            // that moves by itself (`needsAnimationAttributes`) and is no
            // slider, which has a step of its own
            AnimationStep => moves_by_itself && kind != K::Number && kind != K::Angle,
            VerticalIncrement => moves_by_itself && kind == K::Point,
            // `DynamicCaptionPanelD`: any object takes a text as its caption
            UseDynamicCaption | DynamicCaption => drawable,
            // `ShowLabelModel` offers the mode combo with the check box
            LabelMode => labelled,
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
            Color => (drawable || kind == K::Boolean || kind == K::Number && fillable) && !image,
            DynamicSpace | DynamicRed | DynamicGreen | DynamicBlue => drawable && !image,
            // `ColorFunctionModel`: with the colours of what can be filled
            DynamicAlpha => fillable && drawable,
            FillOpacity => fillable || image,
            // The filling panel of the style tab (`FillingPanelD`): the
            // type for every fillable object, the angle slider for the
            // patterns whose tile follows it, the distance for every
            // pattern, the symbol for symbols only, and inverse filling
            // where `isInverseFillable` allows it.
            // GeoButton has a fixed IMAGE type. Its filling panel shows
            // only the picture chooser. ColorObjectModel hides opacity.
            FillType => fillable || kind == K::Button,
            FillInverse => fillable && crate::fill::is_inverse_fillable(c, id),
            HatchAngle => fillable && pattern.has_angle(),
            HatchDistance => fillable && pattern.is_hatch(),
            FillSymbol => fillable && pattern == crate::hatching::Pattern::Symbols,
            // `hasBackgroundColor`: a text, a button, an input box, and a
            // list whose first element has one (`GeoList.hasBackgroundColor`)
            // or that is drawn as a drop-down list
            TextBackground => {
                text || control
                    || (kind == K::List
                        && (file_tag(c, saved, id, "comboBox", "val") == Some("true")
                            || c.elements(id)
                                .and_then(|list| list.get(0))
                                .is_some_and(has_background)))
            }
            TextLatex | Anchor => text,
            // `TextOptionsModel`: a button, an input box and a list have a
            // text style; an input box leaves out bold and italic and
            // switches the font of its content
            TextSize | TextSerif => text || control || kind == K::List,
            TextBold | TextItalic => text || kind == K::Button || kind == K::List,
            CheckboxFixed => checkbox,
            ImageBackground | ImageInterpolate => image,
            // Both angle models also accept lists of angles (`isAngleList`).
            AngleInterval => angle && !c.def(id).is_free(),
            RightAngle => angle,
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
                    || chart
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
                line || angle
                    || list_lines
                    || chart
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
                    || chart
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
            // Lists were handled before the other list-property scans.
            Symbolic => matches!(kind, K::Number | K::Angle | K::Text | K::InputBox),
            // `DecoAngleModel`: `GeoList` hands the decoration to its angles.
            AngleDecoration => matches!(kind, K::Angle | K::List),
            // and `TextOptionsModel.hasRounding`: a dependent text
            Rounding | DecimalPlaces | SignificantFigures => {
                c.input_box_link(id)
                    .is_some_and(|link| c.kind(link).is_number())
                    || (text && !c.is_independent_text(id))
            }
            SegmentStart | SegmentEnd => kind == K::Segment,
            SegmentDecoration => matches!(kind, K::Segment | K::List),
            VectorArrow => kind == K::Vector,
            // `AbsoluteScreenLocationModel`: not a centred image
            Absolute => {
                unanchored_text
                    || kind == K::PenStroke
                    || slider
                    || (image && !centered)
                    || matches!(kind, K::Button | K::InputBox)
            }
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

#[cfg(test)]
mod angle_list_tests {
    use super::*;

    #[test]
    fn angle_interval_checks_beyond_the_canvas_budget_after_edits() {
        let mut c = geo_kernel::script::load(
            "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nn = 4\n\
             S = {Angle(A,B,C), Angle(A,B,C), Angle(A,B,C), Angle(A,B,C), 45°}\n\
             L = Take(S, 1, n)",
        )
        .unwrap();
        let id = c.id("L").unwrap();
        let n = c.id("n").unwrap();
        for (len, expected) in [(4, 3), (5, 4), (4, 3)] {
            c.set_number(n, f64::from(len)).unwrap();
            assert!(Field::AngleInterval.supports(&c, id));
            assert!(Field::RightAngle.supports(&c, id));
            let Choice(intervals) = Field::AngleInterval.input_for(&c, id) else {
                panic!("expected angle intervals");
            };
            assert_eq!(intervals.len(), expected, "list length {len}");
        }
    }

    #[test]
    fn an_undrawn_angle_does_not_hide_a_different_member_kind() {
        let c = geo_kernel::script::load("L = {45°, 1}").unwrap();
        let id = c.id("L").unwrap();
        assert!(!Field::AngleInterval.supports(&c, id));
        assert!(!Field::RightAngle.supports(&c, id));
    }
}
