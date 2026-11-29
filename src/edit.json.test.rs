use super::*;
use serde_json::json;

#[test]
fn operations_read() {
    let none = |_: &Value| -> Result<Box<Model>, String> { Err("no other model".into()) };
    assert_eq!(op(&json!({"op": "set_layer", "material": 0, "layer": 1, "filter_mode": "Blend"}), &none).unwrap(), Op::SetLayer { material: 0, layer: 1, filter_mode: Some(2), texture: None, alpha: None, unshaded: None, two_sided: None, texture_animation: None });
    assert_eq!(
        op(&json!({"op": "transform_vertices", "geoset": 1, "vertices": [3, 4], "scale": 2, "translate": [0, 0, 5]}), &none).unwrap(),
        Op::TransformVertices { geoset: 1, vertices: crate::edit::Vertices::Indices(vec![3, 4]), about: None, scale: [2.0; 3], rotate: [0.0; 3], translate: [0.0, 0.0, 5.0] }
    );
    assert!(op(&json!({"op": "import_geoset", "from": "x.mdx", "geoset": 0}), &none).unwrap_err().contains("no other model"));
    assert!(op(&json!({"op": "fly"}), &none).unwrap_err().contains("no operation"));
}
