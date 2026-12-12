use geo_kernel::{script, Kind, Value};

#[test]
fn a_sequence_captures_the_counter_for_each_function_and_follows_edits() {
    let mut c =
        script::load("n=2\nL=Sequence(x+k*n,k,1,3)\nf=Element(L,2)\na=f(4)\nb=L(3,4)").unwrap();
    let f = c.id("f").unwrap();
    assert_eq!(c.kind(f), Kind::Function);
    assert_eq!(c.function_value(f, 4.0), Some(8.0));
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(8.0));
    assert_eq!(c.value(c.id("b").unwrap()), Value::Number(10.0));
    c.set_number(c.id("n").unwrap(), 3.0).unwrap();
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(10.0));
    assert_eq!(c.value(c.id("b").unwrap()), Value::Number(13.0));
}

#[test]
fn a_sequence_can_copy_plane_functions_with_indexed_coordinates() {
    let c = script::load(
        "P={(3,4),(1,5)}\nw={2,3}\nL=Sequence(Element(w,k)*(x-x(Element(P,k)))+y-y(Element(P,k)),k,1,2)\ng=Element(L,2)\nh(x,y)=Element(L,1)+Element(L,2)\na=h(1,2)\nb=L(2,1,2)",
    ).unwrap();
    let g = c.id("g").unwrap();
    assert_eq!(c.kind(g), Kind::FunctionNVar);
    assert_eq!(c.function_value_xy(g, 1.0, 2.0), Some(-3.0));
    assert_eq!(c.value(c.id("a").unwrap()), Value::Number(-9.0));
    assert_eq!(c.value(c.id("b").unwrap()), Value::Number(-3.0));
}

#[test]
fn a_descending_sequence_preserves_each_plane_inequality() {
    let c = script::load("L=Sequence(y<k*(x+1),k,3,1,-1)\ng=Element(L,2)").unwrap();
    assert_eq!(c.value(c.id("L").unwrap()), Value::List { len: 3 });
    assert_eq!(c.value(c.id("g").unwrap()), Value::FunctionNVar);
}
