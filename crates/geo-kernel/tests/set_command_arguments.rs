use geo_kernel::script::load;

#[test]
fn polygon_and_list_set_commands_keep_distinct_argument_types() {
    let source = "A=(0,0)\nB=(3,0)\nC=(0,2)\np=Polygon(A,B,C)\nL={A,B}\n";
    for expression in [
        "Intersection(p,L)",
        "Remove(p,L)",
        "Union(p,L)",
        "Union(p,A)",
        "Union(p,2)",
    ] {
        let script = format!("{source}result = {expression}");
        assert!(load(&script).is_err(), "{expression}");
    }
}
