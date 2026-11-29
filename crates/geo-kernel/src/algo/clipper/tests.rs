// The expected contours of these tests are what GeoGebra's clipper returns
// for the same polygons, run from the reference sources at commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74.

use super::{overlay, ClipType, Pt};
use crate::expr::{with_work_deadline, work_done, IntersectionWork, MAX_EVALUATION_WORK};

/// Clips the subject polygon `subject` with the clip polygon `clip`.
fn clipped(clip_type: ClipType, subject: &[Pt], clip: &[Pt]) -> Option<Vec<Vec<Pt>>> {
    overlay(subject, clip, clip_type, &IntersectionWork::new())
}

/// The work of one clip on a fresh allowance.
fn work_of(clip_type: ClipType, subject: &[Pt], clip: &[Pt]) -> u64 {
    let before = work_done();
    clipped(clip_type, subject, clip);
    work_done() - before
}

/// A closed axis-aligned square from `(x, y)` with side `s`.
fn square(x: f64, y: f64, s: f64) -> Vec<Pt> {
    vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s)]
}

#[test]
fn overlapping_squares_in_all_four_modes() {
    let subject = square(3.0, 3.0, 4.0);
    let clip = square(1.0, 1.0, 4.0);
    // The contours start where the sweep starts them, and an outer polygon
    // runs counter-clockwise.
    assert_eq!(
        clipped(ClipType::Intersection, &subject, &clip),
        Some(vec![vec![(5.0, 5.0), (3.0, 5.0), (3.0, 3.0), (5.0, 3.0)]])
    );
    assert_eq!(
        clipped(ClipType::Union, &subject, &clip),
        Some(vec![vec![
            (5.0, 3.0),
            (7.0, 3.0),
            (7.0, 7.0),
            (3.0, 7.0),
            (3.0, 5.0),
            (1.0, 5.0),
            (1.0, 1.0),
            (5.0, 1.0)
        ]])
    );
    assert_eq!(
        clipped(ClipType::Difference, &subject, &clip),
        Some(vec![vec![
            (7.0, 7.0),
            (3.0, 7.0),
            (3.0, 5.0),
            (5.0, 5.0),
            (5.0, 3.0),
            (7.0, 3.0)
        ]])
    );
    assert_eq!(
        clipped(ClipType::Xor, &subject, &clip),
        Some(vec![
            vec![
                (7.0, 7.0),
                (3.0, 7.0),
                (3.0, 5.0),
                (5.0, 5.0),
                (5.0, 3.0),
                (7.0, 3.0)
            ],
            vec![
                (5.0, 3.0),
                (3.0, 3.0),
                (3.0, 5.0),
                (1.0, 5.0),
                (1.0, 1.0),
                (5.0, 1.0)
            ],
        ])
    );
}

#[test]
fn squares_touching_at_an_edge() {
    let subject = square(4.0, 0.0, 4.0);
    let clip = square(0.0, 0.0, 4.0);
    // A clip that leaves no area is a valid result without a contour.
    assert_eq!(
        clipped(ClipType::Intersection, &subject, &clip),
        Some(vec![])
    );
    assert_eq!(
        clipped(ClipType::Union, &subject, &clip),
        Some(vec![vec![(0.0, 0.0), (8.0, 0.0), (8.0, 4.0), (0.0, 4.0)]])
    );
    assert_eq!(
        clipped(ClipType::Difference, &subject, &clip),
        Some(vec![vec![(8.0, 4.0), (4.0, 4.0), (4.0, 0.0), (8.0, 0.0)]])
    );
    assert_eq!(
        clipped(ClipType::Xor, &subject, &clip),
        Some(vec![vec![(0.0, 0.0), (8.0, 0.0), (8.0, 4.0), (0.0, 4.0)]])
    );
}

#[test]
fn squares_touching_at_a_vertex() {
    let subject = square(4.0, 4.0, 4.0);
    let clip = square(0.0, 0.0, 4.0);
    let subject_alone = vec![vec![(8.0, 8.0), (4.0, 8.0), (4.0, 4.0), (8.0, 4.0)]];
    let both = vec![
        subject_alone[0].clone(),
        vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)],
    ];
    assert_eq!(
        clipped(ClipType::Intersection, &subject, &clip),
        Some(vec![])
    );
    assert_eq!(
        clipped(ClipType::Union, &subject, &clip),
        Some(both.clone())
    );
    assert_eq!(
        clipped(ClipType::Difference, &subject, &clip),
        Some(subject_alone)
    );
    assert_eq!(clipped(ClipType::Xor, &subject, &clip), Some(both));
}

#[test]
fn one_square_inside_the_other() {
    let small = square(2.0, 2.0, 4.0);
    let big = square(0.0, 0.0, 8.0);
    let inner = vec![vec![(6.0, 6.0), (2.0, 6.0), (2.0, 2.0), (6.0, 2.0)]];
    let outer = vec![vec![(8.0, 8.0), (0.0, 8.0), (0.0, 0.0), (8.0, 0.0)]];
    // The hole runs clockwise, after the polygon that contains it.
    let ring = vec![
        outer[0].clone(),
        vec![(2.0, 2.0), (2.0, 6.0), (6.0, 6.0), (6.0, 2.0)],
    ];
    assert_eq!(
        clipped(ClipType::Intersection, &small, &big),
        Some(inner.clone())
    );
    assert_eq!(clipped(ClipType::Intersection, &big, &small), Some(inner));
    assert_eq!(clipped(ClipType::Union, &small, &big), Some(outer.clone()));
    assert_eq!(clipped(ClipType::Union, &big, &small), Some(outer));
    assert_eq!(clipped(ClipType::Difference, &small, &big), Some(vec![]));
    assert_eq!(
        clipped(ClipType::Difference, &big, &small),
        Some(ring.clone())
    );
    assert_eq!(clipped(ClipType::Xor, &small, &big), Some(ring.clone()));
    assert_eq!(clipped(ClipType::Xor, &big, &small), Some(ring));
}

#[test]
fn self_intersecting_bow_tie() {
    let bow = vec![(0.0, 0.0), (4.0, 4.0), (4.0, 0.0), (0.0, 4.0)];
    let clip = square(1.0, 1.0, 4.0);
    assert_eq!(
        clipped(ClipType::Intersection, &bow, &clip),
        Some(vec![
            vec![(4.0, 4.0), (2.0, 2.0), (3.0, 1.0), (4.0, 1.0)],
            vec![(2.0, 2.0), (1.0, 3.0), (1.0, 1.0)]
        ])
    );
    assert_eq!(
        clipped(ClipType::Union, &bow, &clip),
        Some(vec![vec![
            (4.0, 1.0),
            (5.0, 1.0),
            (5.0, 5.0),
            (1.0, 5.0),
            (1.0, 3.0),
            (0.0, 4.0),
            (0.0, 0.0),
            (1.0, 1.0),
            (3.0, 1.0),
            (4.0, 0.0)
        ]])
    );
    assert_eq!(
        clipped(ClipType::Difference, &bow, &clip),
        Some(vec![
            vec![(1.0, 1.0), (1.0, 3.0), (0.0, 4.0), (0.0, 0.0)],
            vec![(4.0, 1.0), (3.0, 1.0), (4.0, 0.0)]
        ])
    );
    assert_eq!(
        clipped(ClipType::Xor, &bow, &clip),
        Some(vec![
            vec![
                (4.0, 4.0),
                (4.0, 1.0),
                (5.0, 1.0),
                (5.0, 5.0),
                (1.0, 5.0),
                (1.0, 3.0),
                (2.0, 2.0)
            ],
            vec![(1.0, 1.0), (1.0, 3.0), (0.0, 4.0), (0.0, 0.0)],
            vec![(4.0, 0.0), (4.0, 1.0), (3.0, 1.0)],
            vec![(1.0, 1.0), (3.0, 1.0), (2.0, 2.0)]
        ])
    );
}

#[test]
fn duplicate_and_collinear_vertices() {
    let clip = square(0.0, 0.0, 4.0);
    // A triangle with a repeated point, a point on an edge and a repeated
    // closing point.
    let repeated = vec![
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.0),
        (4.0, 0.0),
        (2.0, 4.0),
        (1.0, 4.0),
        (0.0, 4.0),
        (0.0, 4.0),
    ];
    let triangle = vec![vec![(2.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)]];
    assert_eq!(
        clipped(ClipType::Intersection, &repeated, &clip),
        Some(triangle.clone())
    );
    assert_eq!(
        clipped(ClipType::Union, &repeated, &clip),
        Some(vec![vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)]])
    );
    assert_eq!(
        clipped(ClipType::Difference, &repeated, &clip),
        Some(vec![])
    );
    assert_eq!(
        clipped(ClipType::Xor, &repeated, &clip),
        Some(vec![vec![(2.0, 4.0), (4.0, 0.0), (4.0, 4.0)]])
    );
    // An edge that runs back along itself leaves a spike.
    let spike = vec![
        (1.0, 1.0),
        (3.0, 1.0),
        (2.0, 1.0),
        (3.0, 3.0),
        (3.0, 2.0),
        (1.0, 3.0),
        (1.0, 1.0),
    ];
    assert_eq!(
        clipped(ClipType::Intersection, &spike, &clip),
        Some(vec![
            vec![(2.6, 2.2), (1.0, 3.0), (1.0, 1.0), (2.0, 1.0)],
            vec![(3.0, 3.0), (2.6, 2.2), (3.0, 2.0)]
        ])
    );
    // Outside the spike the square has a hole with the spike in it.
    let outside = vec![
        vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)],
        vec![(1.0, 1.0), (1.0, 3.0), (2.6, 2.2), (2.0, 1.0)],
        vec![(2.6, 2.2), (3.0, 3.0), (3.0, 2.0)],
    ];
    assert_eq!(
        clipped(ClipType::Difference, &clip, &spike),
        Some(outside.clone())
    );
    assert_eq!(clipped(ClipType::Xor, &clip, &spike), Some(outside));
}

#[test]
fn identical_polygons() {
    let subject = square(0.0, 0.0, 4.0);
    let same = vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)];
    assert_eq!(
        clipped(ClipType::Intersection, &subject, &same),
        Some(vec![same.clone()])
    );
    assert_eq!(
        clipped(ClipType::Union, &subject, &same),
        Some(vec![same.clone()])
    );
    assert_eq!(clipped(ClipType::Difference, &subject, &same), Some(vec![]));
    assert_eq!(clipped(ClipType::Xor, &subject, &same), Some(vec![]));
    // The polygon given clockwise clips to the same counter-clockwise contour.
    assert_eq!(
        clipped(ClipType::Intersection, &same, &subject),
        Some(vec![same])
    );
}

#[test]
fn disjoint_polygons() {
    let subject = square(10.0, 10.0, 2.0);
    let clip = square(0.0, 0.0, 2.0);
    let subject_alone = vec![vec![(12.0, 12.0), (10.0, 12.0), (10.0, 10.0), (12.0, 10.0)]];
    let both = vec![
        subject_alone[0].clone(),
        vec![(2.0, 2.0), (0.0, 2.0), (0.0, 0.0), (2.0, 0.0)],
    ];
    assert_eq!(
        clipped(ClipType::Intersection, &subject, &clip),
        Some(vec![])
    );
    // A polygon that is not clipped at all comes back from its top right
    // corner.
    assert_eq!(
        clipped(ClipType::Difference, &subject, &clip),
        Some(subject_alone)
    );
    assert_eq!(
        clipped(ClipType::Union, &subject, &clip),
        Some(both.clone())
    );
    assert_eq!(clipped(ClipType::Xor, &subject, &clip), Some(both));
}

#[test]
fn fewer_than_three_vertices() {
    let clip = square(0.0, 0.0, 4.0);
    let whole = vec![vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)]];
    // A path with fewer than three points, or without area, is dropped; the
    // clip goes on with the other one.
    assert_eq!(
        clipped(ClipType::Intersection, &[(1.0, 1.0), (2.0, 2.0)], &clip),
        Some(vec![])
    );
    assert_eq!(
        clipped(
            ClipType::Union,
            &[(1.0, 1.0), (2.0, 2.0), (3.0, 3.0)],
            &clip
        ),
        Some(whole.clone())
    );
    assert_eq!(
        clipped(ClipType::Difference, &clip, &[(1.0, 1.0)]),
        Some(whole)
    );
    // With nothing left to clip, the reference reports an invalid result.
    assert_eq!(
        clipped(
            ClipType::Intersection,
            &[(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)],
            &clip
        ),
        Some(vec![])
    );
    assert_eq!(clipped(ClipType::Union, &[(1.0, 1.0)], &[(1.0, 1.0)]), None);
    assert_eq!(clipped(ClipType::Union, &[], &[]), None);
}

#[test]
fn nan_and_infinite_coordinates() {
    let clip = square(0.0, 0.0, 4.0);
    let mut subject = square(1.0, 1.0, 4.0);
    subject[2] = (f64::NAN, 5.0);
    assert_eq!(clipped(ClipType::Intersection, &subject, &clip), None);
    subject[2] = (f64::INFINITY, 5.0);
    assert_eq!(clipped(ClipType::Intersection, &subject, &clip), None);
    let whole = vec![(4.0, 4.0), (0.0, 4.0), (0.0, 0.0), (4.0, 0.0)];
    // Within the reference's coordinate range the clip goes through ...
    let far = vec![(4.0e18, 0.0), (4.1e18, 0.0), (4.1e18, 1.0), (4.0e18, 1.0)];
    assert_eq!(
        clipped(ClipType::Union, &far, &clip),
        Some(vec![
            whole,
            vec![(4.1e18, 1.0), (4.0e18, 1.0), (4.0e18, 0.0), (4.1e18, 0.0)]
        ])
    );
    // ... beyond it the reference throws, which is an undefined result here.
    let too_far = vec![(5.0e18, 0.0), (5.1e18, 0.0), (5.1e18, 1.0), (5.0e18, 1.0)];
    assert_eq!(clipped(ClipType::Union, &too_far, &clip), None);
}

/// The band between a path and the same path 1 higher.
fn band(lower: Vec<Pt>) -> Vec<Pt> {
    let mut pts = lower.clone();
    for &(x, y) in lower.iter().rev() {
        pts.push((x, y + 1.0));
    }
    pts
}

/// Two zigzag strips that rise by 5 per tooth and cross twice in every gap
/// between two teeth; the second one lies half a tooth to the right.
fn zigzag_pair(teeth: usize) -> (Vec<Pt>, Vec<Pt>) {
    let mut a = Vec::with_capacity(2 * teeth + 1);
    let mut b = Vec::with_capacity(2 * teeth + 1);
    for i in 0..teeth {
        let (x, y) = ((2 * i) as f64, (5 * i) as f64);
        a.push((x, y));
        a.push((x + 1.0, y + 3.0));
        b.push((x + 1.0, y + 2.5));
        b.push((x + 2.0, y + 8.0));
    }
    a.push((2.0 * teeth as f64, 5.0 * teeth as f64));
    b.push((2.0 * teeth as f64 + 1.0, 5.0 * teeth as f64 + 2.5));
    (band(a), band(b))
}

#[test]
fn a_large_zigzag_pair_ends_within_the_budget() {
    // One small contour per tooth, the uppermost first. The lowest one ends
    // where the second strip begins.
    let lowest = vec![
        (1.1428571428571428, 3.2857142857142856),
        (1.4285714285714284, 4.857142857142857),
        (1.1428571428571428, 4.285714285714286),
        (1.0, 3.5),
        (1.0, 3.0),
    ];
    let (a, b) = zigzag_pair(2);
    assert_eq!(
        clipped(ClipType::Intersection, &a, &b),
        Some(vec![
            vec![
                (3.0, 8.0),
                (3.1428571428571423, 8.285714285714285),
                (3.428571428571429, 9.857142857142858),
                (3.1428571428571432, 9.285714285714286),
                (3.0, 8.5),
                (2.8571428571428568, 8.571428571428571),
                (2.571428571428571, 7.7142857142857135),
                (2.857142857142857, 7.571428571428571)
            ],
            lowest.clone()
        ])
    );

    // 4,004 vertices each, about the largest pair the polygon clip lets
    // through: far from the work allowance.
    let (a, b) = zigzag_pair(1000);
    let work = work_of(ClipType::Intersection, &a, &b);
    let result = clipped(ClipType::Intersection, &a, &b).expect("within the budget");
    assert!(work < MAX_EVALUATION_WORK / 4, "{work}");
    assert_eq!(result.len(), 1000);
    assert_eq!(result.iter().map(Vec::len).sum::<usize>(), 8 * 999 + 5);
    assert_eq!(result[999], lowest);
}

/// A comb: `teeth` teeth of height 3 on one baseline, closed by a long
/// edge. All its edges are active in the same scanbeams, so two of them
/// cross `teeth` times `teeth` times.
fn comb(teeth: usize) -> Vec<Pt> {
    let mut pts = vec![(0.0, 0.0)];
    for i in 0..teeth {
        pts.push(((2 * i + 1) as f64, 3.0));
        pts.push(((2 * i + 2) as f64, 0.0));
    }
    pts
}

#[test]
fn an_adversarial_pair_ends_at_the_work_allowance() {
    // The sweep needs more than 2,000,000 units for 8,000 vertices in one
    // scanbeam; it stops at the allowance with an undefined result.
    let (a, b) = (comb(2000), comb(2000));
    let work = IntersectionWork::new();
    let result = with_work_deadline(work_done() + 2_000_000, || {
        overlay(&a, &b, ClipType::Intersection, &work)
    });
    assert_eq!(result, None);
    assert!(work.exhausted());
    assert!(work_done() <= 2_000_000 + 100);
}
