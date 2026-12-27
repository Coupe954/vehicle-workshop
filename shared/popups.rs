//! Generate the controller locally. A package only selects its actuator.
pub const SCRIPT: &str = "vehicle-workshop-popups.luau";
pub const SOURCE: &str = include_str!("popups.luau");

pub fn door(ini: &str) -> bool {
    ini.lines()
        .take_while(|s| s.trim() != "[files]")
        .any(|s| s.trim() == "popup_headlights = door_dside_r")
}

pub fn enabled(ini: &str) -> bool {
    ini.lines()
        .take_while(|s| s.trim() != "[files]")
        .any(|s| s.trim() == "popup_headlights = true")
}

// Only allow package identifiers in the generated Luau string literals.
pub fn controller(names: &[(&str, bool)]) -> std::io::Result<String> {
    let mut rows = String::new();
    for &(name, door) in names {
        if !name.ends_with("_gta5")
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid pop-up vehicle name",
            ));
        }
        rows.push_str(&format!("    [vise.mm3_64(\"{name}\")] = {door},\n"));
    }
    let (before, after) = SOURCE.split_once("    -- WORKSHOP_MODELS").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Missing controller template marker",
        )
    })?;
    Ok(format!("{before}{rows}{after}"))
}

#[cfg(test)]
#[test]
fn only_registered_models_enter_the_controller() {
    let script = controller(&[("alpha_gta5", false), ("beta_gta5", true)]).unwrap();
    for name in ["alpha_gta5", "beta_gta5"] {
        assert!(script.contains(name));
    }
    assert!(controller(&[("x\")\n--_gta5", false)]).is_err());
    assert!(door("[package]\npopup_headlights = door_dside_r\n[files]"));
    assert!(!door("[files]\npopup_headlights = door_dside_r"));
    assert!(!enabled("[files]\npopup_headlights = true"));
}
