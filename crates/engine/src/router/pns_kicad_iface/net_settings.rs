// Port of KiCad 10.0.8 common/project/net_settings.cpp (GetEffectiveNetClass and addMissingDefaults, for nets that resolve to one complete netclass).

use crate::libeval::units::wild_compare_string;
use crate::project::project_file::{NetClass as ProjectNetClass, NetSettings};

use super::KicadIfaceError;

fn is_complete(nc: &ProjectNetClass) -> bool {
    nc.clearance.is_some()
        && nc.track_width.is_some()
        && nc.via_diameter.is_some()
        && nc.via_drill.is_some()
        && nc.microvia_diameter.is_some()
        && nc.microvia_drill.is_some()
        && nc.diff_pair_width.is_some()
        && nc.diff_pair_gap.is_some()
        && nc.wire_width.is_some()
        && nc.bus_width.is_some()
}

pub fn get_effective_net_class(settings: &NetSettings, net_name: &str) -> Result<String, KicadIfaceError> {
    if net_name.is_empty() {
        return Ok(String::from("Default"));
    }

    let mut resolved: Vec<&str> = Vec::new();

    if let Some(names) = settings.netclass_assignments.get(net_name) {
        for name in names {
            if !resolved.contains(&name.as_str()) {
                resolved.push(name);
            }
        }
    }

    for assignment in &settings.netclass_patterns {
        if wild_compare_string(&assignment.pattern, net_name, true) && !resolved.contains(&assignment.netclass.as_str()) {
            resolved.push(&assignment.netclass);
        }
    }

    match resolved.as_slice() {
        [] => Ok(String::from("Default")),
        [name] => match settings.classes.iter().find(|nc| nc.name == *name) {
            Some(nc) if is_complete(nc) => Ok(nc.name.clone()),
            _ => Err(KicadIfaceError::CompositeNetclass { net: net_name.to_string() }),
        },
        _ => Err(KicadIfaceError::CompositeNetclass { net: net_name.to_string() }),
    }
}
