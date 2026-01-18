use fl_native_rust::resample::{resample, Point2D};

#[test]
fn test_import_works() {
    let p = Point2D::new(0.0, 0.0);
    let points = vec![p, Point2D::new(10.0, 0.0)];
    let res = resample(&points, 5);
    assert_eq!(res.len(), 5);
}
