use super::*;

const CUBE: &str = include_str!("cube.step");
const SOLID: &str = "#132 = MANIFOLD_SOLID_BREP('',#131);";
const CORNER: &str = "(10.000000,10.000000,10.000000)";

fn model(text: &str) -> crate::pcb::model3d::s3d_model::S3dModel {
    load_text(text).expect("the cube loads").get_model().expect("the cube has meshes")
}

fn triangles(model: &crate::pcb::model3d::s3d_model::S3dModel) -> usize {
    model.meshes.iter().map(|mesh| mesh.face_idx.len() / 3).sum()
}

#[test]
fn a_cube_in_inches_gives_mm_one_default_and_one_red_mesh() {
    let model = model(CUBE);
    assert_eq!(model.meshes.len(), 2);
    assert_eq!(triangles(&model), 12);
    let mut high = [f32::MIN; 3];
    for position in model.meshes.iter().flat_map(|mesh| &mesh.positions) {
        for axis in 0..3 {
            high[axis] = high[axis].max(position[axis]);
        }
    }
    assert!(high.iter().all(|&extent| (extent - 254.0).abs() < 1e-3), "{high:?}");
    let red = model.meshes.iter().find(|mesh| model.materials[mesh.material_idx as usize].diffuse == [1.0, 0.0, 0.0]).expect("the red face");
    assert_eq!(red.face_idx.len() / 3, 2);
    assert!(red.normals.iter().all(|normal| (normal[2] - 1.0).abs() < 1e-6));
    let grey = model.meshes.iter().find(|mesh| mesh.material_idx != red.material_idx).unwrap();
    assert_eq!(model.materials[grey.material_idx as usize].diffuse, [0.6; 3]);
}

#[test]
fn a_shell_that_is_not_a_solid_is_drawn_on_both_sides() {
    assert_eq!(triangles(&model(&CUBE.replace(SOLID, ""))), 24);
}

#[test]
fn a_vertex_that_is_not_finite_gives_no_model_instead_of_a_loop_in_truck() {
    let text = CUBE.replace(CORNER, "(1.E999,10.000000,10.000000)");
    assert_eq!(load_text(&text).unwrap_err(), StepError::NonFinite);
}

#[test]
fn text_that_is_not_step_gives_no_model() {
    assert_eq!(load_text("not a STEP file").unwrap_err(), StepError::Syntax);
}
