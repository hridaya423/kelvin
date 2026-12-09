use std::collections::HashSet;

use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use crate::shell::{State, View};

fn open_on(s: &mut State, reference: &str) {
    s.set_view(View::Schematic);
    let found = {
        let Some(schematic) = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()) else { return };
        let Some(sheets) = s.sheets.as_ref() else { return };
        sheets.screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.fields.iter().any(|field| field.name == "Reference" && field.text.text == reference) => Some(symbol.uuid),
            _ => None,
        })
    };
    let Some(id) = found else { return };
    s.set_selection(HashSet::from([id]));
    s.open_sim_model_dialog();
}

pub fn selected(s: &mut State) {
    open_on(s, "R1");
    s.close_sim_model_dialog();
}

pub fn open(s: &mut State) {
    open_on(s, "R1");
}

pub fn transistor(s: &mut State) {
    open_on(s, "Q1");
    s.sim_model_edit(json!({ "op": "choose_device", "device": "NPN" }));
}

pub fn library(s: &mut State) {
    let _ = std::fs::remove_file(library_kept(s));
}

pub fn library_kept(s: &mut State) -> std::path::PathBuf {
    open_on(s, "D1");
    let path = std::env::temp_dir().join("kelvin-sim-model-scene.lib");
    std::fs::write(&path, ".model DSWITCH D(Is=2.5e-9 Rs=0.5 N=1.7 Cjo=4p)\n.model DFAST D(Is=1e-14 Rs=1.2 Cjo=1p)\n.model DPOWER D(Is=8e-9 Rs=0.02 Cjo=60p)\n").expect("scene sim_model_dialog library: write library file");
    s.sim_model_edit(json!({ "op": "set_source", "source": "library" }));
    s.sim_model_edit(json!({ "op": "set_library", "path": path.to_string_lossy() }));
    s.sim_model_edit(json!({ "op": "choose_model", "name": "DFAST" }));
    path
}

const IBIS_FILE: &str = r#"[IBIS Ver]      1.1  |Let's test a comment      
[Comment char]  #_char 
[File name]     ibis_v1_1.ibs 
[File Rev]      1.0  #Let's test a comment  
[Date]          26/08/2021 
[Source]        This is the
                source for the files
[Notes]         We can have some
                Notes 

[Disclaimer] This is NOT a valid component.

[Component]     Virtual
[Manufacturer]  KiCad    
[Package]     
R_pkg           50m             40m             60m 
L_pkg           2n              NA              NA
C_pkg           10p             NA              NA

[Pin]   signal_name     model_name      R_pin   L_pin   C_pin             
  1     VCC             POWER           5mm      2n      NA            
  2     GND             GND             55m      NA      NA               
  3     X               Input           55m      NA      0.2p
  4     Y               Output          55m      2n      0.2p

[Model]         Input
Model_type      Input
Polarity        Non-Inverting
Enable          Active-High
Vinl = 0.8V                            
Vinh = 2.0V                    
C_comp          1.0pF          0.5pF          2.0pF 

[Voltage range]         5.0V            4.5V            5.5V 

[GND_clamp]
# 
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V    -50.0m     NA        NA
   0.0V      0         NA        NA
   5.0V      0         NA        NA
[POWER_clamp]
# 
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V     50.0m     NA        NA
   0.0V      0         NA        NA
   5.0V      0         NA        NA

[Model]         Output
Model_type      Output
Polarity        Non-Inverting
Enable          Active-High
C_comp          10.0pF          8.0pF          15.0pF 

[Voltage range]         5.0V            4.5V            5.5V 
[Pulldown]
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V    -50.0m     -40.0m     -60.0m 
   0.0V      0         0         0
   5.0V      500.0m     400.0m     600.0m 
   10.0V     550.0m     440.0m     660.0m 
[Pullup]
# 
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V     50.0m      40.0m      60.0m 
   0.0V      0         0         0
   5.0V      -500.0m     -400.0m     -600.0m 
   10.0V     -550.0m     -440.0m     -660.0m 
[GND_clamp]
# 
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V    -500.0m     NA        NA
   -0.7V      0         NA        NA
   5.0V      0         NA        NA
[POWER_clamp]
# 
#  Voltage   I(typ)    I(min)    I(max)
# 
   -5.0V     500.0m     NA        NA
   -0.7V      0         NA        NA
   5.0V      0         NA        NA

[Ramp]
# variable      typ              min              max 
dV/dt_r         3.0/30n          2.8/30n          NA
dV/dt_f         3.0/20n          2.8/20n          3.2/20n

[END]
"#;

pub fn ibis(s: &mut State) {
    let _ = std::fs::remove_file(ibis_kept(s));
}

pub fn ibis_kept(s: &mut State) -> std::path::PathBuf {
    open_on(s, "D1");
    let path = std::env::temp_dir().join("kelvin-sim-model-scene.ibs");
    std::fs::write(&path, IBIS_FILE).expect("scene sim_model_dialog ibis: write IBIS file");
    s.sim_model_edit(json!({ "op": "set_source", "source": "library" }));
    s.sim_model_edit(json!({ "op": "set_library", "path": path.to_string_lossy() }));
    s.sim_model_edit(json!({ "op": "choose_model", "name": "Virtual" }));
    s.sim_model_edit(json!({ "op": "set_ibis_pin", "pin": "4" }));
    path
}

pub fn embedded(s: &mut State) {
    open_on(s, "D1");
    let path = std::env::temp_dir().join("kelvin-sim-model-embed.lib");
    std::fs::write(&path, ".model DSWITCH D(Is=2.5e-9 Rs=0.5 N=1.7 Cjo=4p)\n.model DFAST D(Is=1e-14 Rs=1.2 Cjo=1p)\n").expect("scene sim_model_dialog embedded: write library file");
    s.sim_model_edit(json!({ "op": "set_source", "source": "library" }));
    s.sim_model_toggle_embed();
    s.sim_model_edit(json!({ "op": "set_library", "path": path.to_string_lossy(), "embed": true }));
    s.sim_model_edit(json!({ "op": "choose_model", "name": "DFAST" }));
    let _ = std::fs::remove_file(&path);
}
